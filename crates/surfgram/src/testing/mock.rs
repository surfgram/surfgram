//! Test utilities for driving a [`Bot`](crate::Bot) without the Telegram network.

use crate::media::upload::Attachment;
use crate::methods::{ApiMethod, Method};
use crate::runtime::{BoxFuture, Error, Transport};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

/// A recorded Bot API call.
#[derive(Clone, Debug)]
pub struct Call {
    pub method: &'static str,
    pub params: Value,
    pub files: Vec<String>,
}

impl Call {
    /// Returns the typed method enum when the name matches a known Bot API method.
    pub fn method(&self) -> Option<Method> {
        Method::ALL
            .iter()
            .copied()
            .find(|method| method.as_str() == self.method)
    }

    /// Decodes recorded params into a strongly-typed request params struct.
    pub fn params_as<T: DeserializeOwned>(&self) -> Result<T, serde_json::Error> {
        serde_json::from_value(self.params.clone())
    }
}

/// A transport that returns queued responses and records every call.
///
/// ```
/// use surfgram::testing::MockTransport;
/// use serde_json::json;
///
/// let transport = MockTransport::new();
/// transport.push("sendMessage", json!({ "message_id": 1, "date": 0, "chat": { "id": 1, "type": "private" }, "text": "hi" }));
/// ```
#[derive(Clone, Default)]
pub struct MockTransport {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    responses: Mutex<HashMap<&'static str, VecDeque<Value>>>,
    calls: Mutex<Vec<Call>>,
}

impl MockTransport {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues a raw JSON response for the next call to `method`.
    pub fn push(&self, method: &'static str, response: Value) {
        lock(&self.inner.responses)
            .entry(method)
            .or_default()
            .push_back(response);
    }

    /// Queues a typed response for the next call to method `M`.
    ///
    /// Panics if the response cannot be serialized.
    pub fn answer<M>(&self, response: M::Response)
    where
        M: ApiMethod,
        M::Response: Serialize,
    {
        let value = serde_json::to_value(response).unwrap_or_else(|e| {
            panic!(
                "MockTransport: failed to serialize {} response: {e}",
                M::METHOD
            )
        });
        self.push(M::METHOD.as_str(), value);
    }

    /// All calls recorded so far, in order.
    pub fn calls(&self) -> Vec<Call> {
        lock(&self.inner.calls).clone()
    }

    /// Number of recorded calls.
    pub fn call_count(&self) -> usize {
        lock(&self.inner.calls).len()
    }

    /// Calls to a specific method, in order.
    pub fn calls_to(&self, method: Method) -> Vec<Call> {
        let name = method.as_str();
        lock(&self.inner.calls)
            .iter()
            .filter(|call| call.method == name)
            .cloned()
            .collect()
    }

    pub fn last_call(&self, method: &'static str) -> Option<Call> {
        lock(&self.inner.calls)
            .iter()
            .rev()
            .find(|call| call.method == method)
            .cloned()
    }

    /// Returns the last call to method `M`, decoded as typed request params.
    pub fn last<M>(&self) -> Option<M>
    where
        M: ApiMethod + DeserializeOwned,
    {
        self.last_call(M::METHOD.as_str())?.params_as::<M>().ok()
    }

    /// Returns the last call to method `M`, decoded as typed request params.
    ///
    /// Panics when there is no call or params cannot be decoded.
    pub fn expect<M>(&self) -> M
    where
        M: ApiMethod + DeserializeOwned,
    {
        let name = M::METHOD.as_str();
        let call = self
            .last_call(name)
            .unwrap_or_else(|| panic!("MockTransport: expected a call to `{name}`"));
        call.params_as::<M>()
            .unwrap_or_else(|e| panic!("MockTransport: failed to decode `{name}` params: {e}"))
    }

    /// Panics unless exactly `n` calls were recorded.
    pub fn assert_calls(&self, n: usize) {
        let actual = self.call_count();
        assert_eq!(
            actual,
            n,
            "MockTransport: expected {n} call(s), got {actual}: {:?}",
            self.calls().iter().map(|c| c.method).collect::<Vec<_>>()
        );
    }

    /// Panics unless exactly `n` calls to `method` were recorded.
    pub fn assert_calls_to(&self, method: Method, n: usize) {
        let actual = self.calls_to(method).len();
        assert_eq!(
            actual, n,
            "MockTransport: expected {n} call(s) to `{}`, got {actual}",
            method
        );
    }

    fn record(&self, method: &'static str, params: Value, files: Vec<String>) {
        lock(&self.inner.calls).push(Call {
            method,
            params,
            files,
        });
    }

    fn response(&self, method: &'static str) -> Result<Value, Error> {
        lock(&self.inner.responses)
            .get_mut(method)
            .and_then(VecDeque::pop_front)
            .ok_or_else(|| {
                Error::Transport(format!("MockTransport: no response queued for `{method}`"))
            })
    }
}

impl Transport for MockTransport {
    fn send(&self, method: &'static str, params: Value) -> BoxFuture<'_, Result<Value, Error>> {
        Box::pin(async move {
            self.record(method, params, Vec::new());
            self.response(method)
        })
    }

    fn send_multipart(
        &self,
        method: &'static str,
        params: Value,
        files: Vec<Attachment>,
    ) -> BoxFuture<'_, Result<Value, Error>> {
        Box::pin(async move {
            let files = files.iter().map(|file| file.name().to_owned()).collect();
            self.record(method, params, files);
            self.response(method)
        })
    }

    fn download(&self, file_path: String) -> BoxFuture<'_, Result<Vec<u8>, Error>> {
        Box::pin(async move {
            self.record("download", Value::String(file_path), Vec::new());
            match self.response("download")? {
                Value::String(text) => Ok(text.into_bytes()),
                other => Ok(other.to_string().into_bytes()),
            }
        })
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}
