//! Runs a WASI build of CPython inside wasmtime.
//!
//! The guest gets no network, no host environment and no host files other
//! than a read-only copy of the Python standard library.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use wasmtime::{Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};
use wasmtime_wasi::p1::{self, WasiP1Ctx};
use wasmtime_wasi::p2::pipe::{MemoryInputPipe, MemoryOutputPipe};
use wasmtime_wasi::{FsPerms, I32Exit, WasiCtxBuilder};

/// How often a running guest yields, so that the timeout can stop a busy loop.
const TICK: Duration = Duration::from_millis(50);

pub struct Limits {
    pub timeout: Duration,
    pub memory_bytes: usize,
    pub output_bytes: usize,
}

pub struct Outcome {
    pub exit_code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

pub enum Error {
    Timeout,
    Failed(String),
}

fn failed(error: impl std::fmt::Display) -> Error {
    Error::Failed(format!("{error:#}"))
}

struct State {
    wasi: WasiP1Ctx,
    limits: StoreLimits,
}

fn engine() -> Result<&'static Engine, Error> {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    if let Some(engine) = ENGINE.get() {
        return Ok(engine);
    }
    let mut config = Config::new();
    config.epoch_interruption(true);
    let engine = Engine::new(&config).map_err(failed)?;
    Ok(ENGINE.get_or_init(|| {
        let ticker = engine.clone();
        thread::spawn(move || loop {
            thread::sleep(TICK);
            ticker.increment_epoch();
        });
        engine
    }))
}

/// Compiling the interpreter takes seconds, so keep the last one compiled.
fn module(path: &Path) -> Result<Module, Error> {
    static CACHE: Mutex<Option<(PathBuf, Module)>> = Mutex::new(None);
    let mut cache = CACHE.lock().map_err(failed)?;
    if let Some((cached, module)) = cache.as_ref() {
        if cached == path {
            return Ok(module.clone());
        }
    }
    let module = Module::from_file(engine()?, path).map_err(failed)?;
    *cache = Some((path.to_path_buf(), module.clone()));
    Ok(module)
}

/// Run `code` with the interpreter in `runtime` (`python.wasm` and `lib/`).
pub fn run(runtime: &Path, code: &str, limits: Limits) -> Result<Outcome, Error> {
    let module = module(&runtime.join("python.wasm"))?;
    let stdout = MemoryOutputPipe::new(limits.output_bytes);
    let stderr = MemoryOutputPipe::new(limits.output_bytes);

    let mut wasi = WasiCtxBuilder::new();
    wasi.args(&["python", "-B", "-"])
        .env("PYTHONHOME", "/")
        .stdin(MemoryInputPipe::new(code.as_bytes().to_vec()))
        .stdout(stdout.clone())
        .stderr(stderr.clone())
        .preopened_dir(runtime.join("lib"), "/lib", FsPerms::ReadOnly)
        .map_err(failed)?;
    let state = State {
        wasi: wasi.build_p1(),
        limits: StoreLimitsBuilder::new()
            .memory_size(limits.memory_bytes)
            .build(),
    };

    let engine = engine()?;
    let mut store = Store::new(engine, state);
    store.limiter(|state| &mut state.limits);
    store.set_epoch_deadline(1);
    store.epoch_deadline_async_yield_and_update(1);
    let mut linker = Linker::new(engine);
    p1::add_to_linker_async(&mut linker, |state: &mut State| &mut state.wasi).map_err(failed)?;

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .map_err(failed)?;
    // The timeout also covers host calls that block, such as time.sleep().
    let finished = runtime.block_on(async {
        tokio::time::timeout(limits.timeout, async {
            let instance = linker.instantiate_async(&mut store, &module).await?;
            let start = instance.get_typed_func::<(), ()>(&mut store, "_start")?;
            start.call_async(&mut store, ()).await
        })
        .await
    });

    let exit_code = match finished {
        Err(_) => return Err(Error::Timeout),
        Ok(Ok(())) => 0,
        Ok(Err(error)) => match error.downcast_ref::<I32Exit>() {
            Some(exit) => exit.0,
            None => return Err(failed(error)),
        },
    };
    Ok(Outcome {
        exit_code,
        stdout: stdout.contents().to_vec(),
        stderr: stderr.contents().to_vec(),
    })
}
