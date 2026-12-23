//! Spike S9: runs the benchmark. Natively it prints JSON (`--hashes` prints only the state hashes); in the browser the page
//! calls the exported functions. Throw-away experiment (plan section 9, M0).

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), serde_json::Error> {
    use serde_json::json;
    use spike_s9_collision::bench::{Run, hashes, jobs, memory};

    let report = if std::env::args().any(|argument| argument == "--hashes") {
        json!({ "hashes": hashes() })
    } else {
        let begin = std::time::Instant::now();
        let clock = || begin.elapsed().as_secs_f64() * 1e6;
        let runs: Vec<Run> = jobs().map(|job| job.run(&clock)).collect();
        json!({ "runs": runs, "memory_bytes": memory(), "hashes": hashes() })
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {
    console_error_panic_hook::set_once();
}

#[cfg(target_arch = "wasm32")]
mod page {
    use spike_s9_collision::bench;
    use spike_s9_collision::scene::Case;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub fn job_count() -> usize {
        bench::jobs().count()
    }

    /// Times one job and returns the run as JSON.
    #[wasm_bindgen]
    pub fn run_job(index: usize) -> Result<String, JsError> {
        let performance = web_sys::window().and_then(|window| window.performance());
        let performance = performance.ok_or_else(|| JsError::new("no clock"))?;
        let job = bench::jobs().nth(index).ok_or_else(|| JsError::new("no such job"))?;
        Ok(serde_json::to_string(&job.run(&|| performance.now() * 1000.0))?)
    }

    #[wasm_bindgen]
    pub fn hashes() -> Result<String, JsError> {
        Ok(serde_json::to_string(&bench::hashes())?)
    }

    /// Not called `memory`, because the module already exports its memory under that name.
    #[wasm_bindgen]
    pub fn memory_use() -> Result<String, JsError> {
        Ok(serde_json::to_string(&bench::memory())?)
    }

    /// Hash of the first steps of a case.
    #[wasm_bindgen]
    pub fn state_hash(case: &str, seed: u32, steps: u32) -> Result<String, JsError> {
        let case = Case::ALL.into_iter().find(|it| it.name() == case);
        let case = case.ok_or_else(|| JsError::new("no such case"))?;
        Ok(format!("{:016x}", bench::state_hash(case, seed.into(), steps)))
    }
}
