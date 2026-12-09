//! Test utilities for driving a [`Bot`](crate::Bot) without the Telegram network.

use crate::media::upload::Attachment;
use crate::runtime::{BoxFuture, Error, Transport};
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

    /// Queues `response` for the next call to `method`.
    pub fn push(&self, method: &'static str, response: Value) {
        lock(&self.inner.responses)
            .entry(method)
            .or_default()
            .push_back(response);
    }

    /// All calls recorded so far, in order.
    pub fn calls(&self) -> Vec<Call> {
        lock(&self.inner.calls).clone()
    }

    pub fn last_call(&self, method: &'static str) -> Option<Call> {
        lock(&self.inner.calls)
            .iter()
            .rev()
            .find(|call| call.method == method)
            .cloned()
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
