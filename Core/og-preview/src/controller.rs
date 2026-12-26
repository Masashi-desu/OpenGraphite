//! A window can have one active browser and one installer. Backpressure keeps
//! the number of screenshots in memory bounded even while the UI is hidden.
use super::*;

struct Task {
    cancel: Cancel,
    join: Option<thread::JoinHandle<()>>,
}
impl Drop for Task {
    fn drop(&mut self) {
        self.cancel.cancel();
        if let Some(task) = self.join.take() {
            let _ = task.join();
        }
    }
}
type Sink = mpsc::SyncSender<Value>;

fn publish(tx: &Sink, mut event: Value, cancel: &Cancel) {
    while cancel.check().is_ok() {
        match tx.try_send(event) {
            Ok(()) | Err(mpsc::TrySendError::Disconnected(_)) => break,
            Err(mpsc::TrySendError::Full(v)) => {
                event = v;
                thread::sleep(Duration::from_millis(15));
            }
        }
    }
}
fn failure(event: &str, engine: Engine, message: &str) -> Value {
    json!({"event":event,"engine":engine.name(),"error":message})
}
struct Running {
    _task: Task,
    requests: Sink,
    events: mpsc::Receiver<Value>,
    engine: Engine,
    generation: u64,
}

pub struct Controller {
    catalog: Catalog,
    active: Option<Running>,
    install: Option<(Task, Engine, mpsc::Receiver<Value>)>,
}
impl Controller {
    pub fn new(support: &Path) -> Self {
        Self {
            catalog: Catalog::new(support),
            active: None,
            install: None,
        }
    }
    pub fn stop(&mut self) {
        self.active = None;
    }
    pub fn dispatch(&mut self, r: &Value) -> Result<Value> {
        let name = || Engine::parse(text(r, "engine"));
        match text(r, "op") {
            "engine.list" => Ok(self.catalog.list()),
            "engine.install" => {
                self.install(name()?)?;
                Ok(Value::Null)
            }
            "engine.cancel" => {
                self.install = None;
                Ok(self.catalog.list())
            }
            "engine.remove" => {
                let engine = name()?;
                if self.active.as_ref().is_some_and(|s| s.engine == engine) {
                    self.stop()
                }
                self.catalog.remove(engine)
            }
            "engine.activate" => {
                let engine = name()?;
                let generation = r["generation"].as_u64().ok_or("切替番号がありません。")?;
                self.activate(engine, generation)?;
                Ok(Value::Null)
            }
            "engine.stop" => {
                self.stop();
                Ok(Value::Null)
            }
            "engine.events" => Ok(self.poll()),
            "engine.render" => {
                let active = self
                    .active
                    .as_ref()
                    .ok_or("検証エンジンが起動していません。")?;
                if name()? != active.engine || r["generation"] != active.generation {
                    return Err("切替前の要求です。".into());
                }
                active
                    .requests
                    .try_send(r.clone())
                    .map_err(|_| "検証リクエストを送信できませんでした。")?;
                Ok(Value::Null)
            }
            _ => Err("指定されたエンジンの操作には対応していません。".into()),
        }
    }
    fn poll(&mut self) -> Value {
        if let Some((_, engine, rx)) = &self.install {
            let poll = match rx.try_recv() {
                Ok(event) => Some(event),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(failure(
                    "installed",
                    *engine,
                    "パックの準備が中断されました。",
                )),
            };
            if let Some(event) = poll {
                if event["event"] == "installed" {
                    self.install = None;
                }
                return event;
            }
        }
        if let Some(active) = &self.active {
            let poll = match active.events.try_recv() {
                Ok(event) => Some(event),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(failure(
                    "stopped",
                    active.engine,
                    "検証エンジンの制御が中断されました。",
                )),
            };
            if let Some(mut event) = poll {
                event["engine"] = json!(active.engine.name());
                event["generation"] = json!(active.generation);
                if event["event"] == "stopped" {
                    self.stop()
                }
                return event;
            }
        }
        Value::Null
    }
    fn install(&mut self, engine: Engine) -> Result<()> {
        if self.install.is_some() {
            return Err("別のインストールが進行中です。".into());
        }
        let catalog = self.catalog.clone();
        let cancel = Cancel::default();
        let flag = cancel.clone();
        let (tx, rx) = mpsc::sync_channel(4);
        let join=thread::Builder::new().name("og-install".into()).spawn(move||{
            let event=match catalog.install(engine,&flag,|stage,received,total|{
                let _=tx.try_send(json!({"event":"progress","engine":engine.name(),"stage":stage,"received":received,"total":total}));
            }){
                Ok(data)=>json!({"event":"installed","engine":engine.name(),"data":data}),
                Err(e)=>failure("installed",engine,&e.message),
            };
            publish(&tx,event,&flag)
        })?;
        self.install = Some((
            Task {
                cancel,
                join: Some(join),
            },
            engine,
            rx,
        ));
        Ok(())
    }
    fn activate(&mut self, engine: Engine, generation: u64) -> Result<()> {
        self.stop();
        let catalog = self.catalog.clone();
        let cancel = Cancel::default();
        let flag = cancel.clone();
        let (tx, events) = mpsc::sync_channel(2);
        let (requests, rx) = mpsc::sync_channel::<Value>(16);
        let join = thread::Builder::new()
            .name("og-render".into())
            .spawn(move || {
                let result = (|| -> Result<()> {
                    let mut worker = Worker::open(&catalog, engine, &flag)?;
                    publish(&tx, json!({"event":"started","actual":worker.info}), &flag);
                    while flag.check().is_ok() {
                        match rx.recv_timeout(Duration::from_millis(100)) {
                            Ok(request) => {
                                let mut result = match worker.render_reply(&request, &flag)? {
                                    Ok(mut result) => {
                                        result["event"] = json!("rendered");
                                        result
                                    }
                                    Err(error) => failure("renderFailed", engine, &error.message),
                                };
                                for k in ["instance", "card", "revision", "ticket"] {
                                    result[k] = request[k].clone();
                                }
                                publish(&tx, result, &flag);
                            }
                            Err(mpsc::RecvTimeoutError::Timeout) => {
                                if worker.stopped() {
                                    return Err("検証エンジンが終了しました。".into());
                                }
                            }
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    publish(&tx, failure("stopped", engine, &e.message), &flag)
                }
            })?;
        self.active = Some(Running {
            _task: Task {
                cancel,
                join: Some(join),
            },
            requests,
            events,
            engine,
            generation,
        });
        Ok(())
    }
}
