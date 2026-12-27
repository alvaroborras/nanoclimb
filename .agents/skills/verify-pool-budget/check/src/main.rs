use loom::{sync::Arc, thread};
use nanoclimb::NanoUsd;
use std::{
    path::Path,
    process::ExitCode,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

struct FixedPlan {
    total_budget_usd: Option<NanoUsd>,
}

fn load_plan(path: &Path) -> Result<FixedPlan, ()> {
    Ok(FixedPlan {
        total_budget_usd: Some(NanoUsd::from_nano(path.to_str().unwrap().parse().unwrap())),
    })
}

#[allow(dead_code)]
mod production {
    use super::{NanoUsd, load_plan};
    use loom::sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    };
    use std::path::PathBuf;
    include!(concat!(env!("OUT_DIR"), "/budget.rs"));
}

fn main() -> ExitCode {
    let mut failed = false;
    for cap in [6, 7] {
        // Only collect outcomes outside Loom. These flags never affect the schedule.
        let errors = std::sync::Arc::new([const { AtomicBool::new(false) }; 3]);
        let observed = errors.clone();
        loom::model(move || {
            let budget = Arc::new(production::LivePoolBudget::new(
                cap.to_string().into(),
                2,
                NanoUsd::from_nano(3),
                Some(NanoUsd::from_nano(cap)),
            ));
            budget.set_slot_inflight(0, 2);
            budget.set_slot_inflight(1, 1);
            let expected = 6 >= cap;
            let record = |phase: usize| {
                if budget.refresh_and_exceeded() != expected {
                    observed[phase].store(true, Relaxed);
                }
            };
            record(0);
            let writer = budget.clone();
            let finish = thread::spawn(move || writer.commit_slot(0, NanoUsd::from_nano(5)));
            record(1);
            finish.join().unwrap();
            record(2);
        });
        for (error, phase) in errors.iter().zip(["before", "concurrent with", "after"]) {
            let bad = error.load(Relaxed);
            failed |= bad;
            let result = if !bad {
                "PASS"
            } else if cap == 6 {
                "FAIL missed stop"
            } else {
                "FAIL false stop"
            };
            println!("{result}: {phase} commit_slot, spend=6 cap={cap} nano-USD");
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
