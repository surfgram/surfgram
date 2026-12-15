use std::any::TypeId;
use std::sync::Arc;

use surfgram_fsm::{Fsm, FsmStorage, Key, MemoryStorage};

#[derive(Clone, Debug, PartialEq)]
enum MyState {
    A,
    B(i64),
}

impl Fsm for MyState {
    fn duplicate(&self) -> Self {
        self.clone()
    }
    fn state_name() -> &'static str {
        "my_state"
    }
    fn to_json(&self) -> Option<serde_json::Value> {
        Some(match self {
            MyState::A => serde_json::json!(["A"]),
            MyState::B(v) => serde_json::json!(["B", v]),
        })
    }
    fn from_json(value: serde_json::Value) -> Option<Self> {
        let arr = value.as_array()?;
        match arr.first()?.as_str()? {
            "A" => Some(MyState::A),
            "B" => Some(MyState::B(arr.get(1)?.as_i64()?)),
            _ => None,
        }
    }
}

#[tokio::test]
async fn memory_storage_roundtrip() {
    let storage = MemoryStorage::default();
    let key = Key {
        chat: Some(1),
        user: 2,
    };
    let ty = TypeId::of::<MyState>();

    assert!(storage.get(key, ty).await.unwrap().is_none());
    storage
        .set(key, ty, Arc::new(MyState::B(42)))
        .await
        .unwrap();
    let got = storage.get(key, ty).await.unwrap().unwrap();
    let got = got.downcast::<MyState>().unwrap();
    assert_eq!(*got, MyState::B(42));

    storage.clear(key, ty).await.unwrap();
    assert!(storage.get(key, ty).await.unwrap().is_none());
}

#[cfg(feature = "sqlite-storage")]
#[tokio::test]
async fn sqlite_storage_json_roundtrip_and_clear() {
    use surfgram_fsm::{FsmStorage, SqliteStorage};
    let dir = std::env::temp_dir().join(format!("surfgram-fsm-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("state.db");
    let storage = SqliteStorage::try_new(&path).unwrap();
    let key = Key {
        chat: Some(10),
        user: 20,
    };
    let name = MyState::state_name();

    assert!(storage.get_json(key, name).await.unwrap().is_none());
    storage
        .set_json(key, name, MyState::A.to_json().unwrap())
        .await
        .unwrap();
    let got = storage.get_json(key, name).await.unwrap().unwrap();
    assert_eq!(MyState::from_json(got).unwrap(), MyState::A);

    storage.clear_json(key, name).await.unwrap();
    assert!(storage.get_json(key, name).await.unwrap().is_none());

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);
}

#[tokio::test]
async fn memory_storage_isolated_by_key_and_type() {
    let storage = MemoryStorage::default();
    let k1 = Key {
        chat: Some(1),
        user: 1,
    };
    let k2 = Key {
        chat: Some(1),
        user: 2,
    };
    let ty = TypeId::of::<MyState>();

    storage.set(k1, ty, Arc::new(MyState::A)).await.unwrap();
    storage.set(k2, ty, Arc::new(MyState::B(9))).await.unwrap();

    let a = storage
        .get(k1, ty)
        .await
        .unwrap()
        .unwrap()
        .downcast::<MyState>()
        .unwrap();
    let b = storage
        .get(k2, ty)
        .await
        .unwrap()
        .unwrap()
        .downcast::<MyState>()
        .unwrap();
    assert_eq!(*a, MyState::A);
    assert_eq!(*b, MyState::B(9));
}

#[tokio::test]
async fn memory_storage_concurrent_writes_do_not_panic() {
    let storage = Arc::new(MemoryStorage::default());
    let key = Key {
        chat: Some(1),
        user: 1,
    };
    let ty = TypeId::of::<MyState>();
    let mut handles = Vec::new();
    for i in 0..20_i64 {
        let storage = storage.clone();
        handles.push(tokio::spawn(async move {
            storage.set(key, ty, Arc::new(MyState::B(i))).await.unwrap();
        }));
    }
    for h in handles {
        h.await.unwrap();
    }
    let got = storage
        .get(key, ty)
        .await
        .unwrap()
        .unwrap()
        .downcast::<MyState>()
        .unwrap();
    match *got {
        MyState::B(v) => assert!((0..20).contains(&v)),
        _ => panic!("unexpected state"),
    }
}
