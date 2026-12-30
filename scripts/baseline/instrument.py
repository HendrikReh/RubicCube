"""Instrument an archived daeb868 checkout, leaving the measured release source alone."""
import os
from pathlib import Path

src = Path(os.environ["CARGO_TARGET_DIR"]) / "measurement-repo/crates/app/src"


def insert(file, needle, probe):
    path = src / file
    text = path.read_text()
    if text.count(needle) != 1:
        raise RuntimeError(f"expected unmodified daeb868 source in {file}")
    path.write_text(text.replace(needle, probe + "\n" + needle))


insert("ui/panel.rs", "    let (content, mut scroll)", '    println!("probe rebuild");')
insert("script.rs", "            let mut frames = std::mem::take",
       '            println!("probe frames {} {:?}", rest.join(" "), script.frames);')
insert("script.rs", '        "quit" => {', '''
        "probe-search" => {
            world.write_message(crate::actions::Action::Solve(crate::game::Method::Shortest));
        }
        "probe-stop" => {
            world.write_message(crate::actions::Action::Stop);
        }''')
insert("game.rs", "/// Building the tables", """
pub type Stop = std::sync::Arc<std::sync::OnceLock<std::time::Instant>>;
pub static STOP: std::sync::Mutex<Option<Stop>> = std::sync::Mutex::new(None);""")
# Give each search a distinct timestamp. A late worker must never observe
# a later request's Stop, even if it runs past the gap between samples.
insert("game.rs", "        jobs.solution = Some(AsyncComputeTaskPool", """
        let probe_stop = Stop::default();
        *STOP.lock().unwrap() = Some(probe_stop.clone());""")
insert("actions.rs", "                let guided = coach.is_guiding();", """
                assert_eq!(game.phase, Phase::Computing);
                game::STOP.lock().unwrap().as_ref().unwrap().set(std::time::Instant::now()).unwrap();""")
insert("game.rs", "                    Found::Turns(solution.turns", """
                    if let Some(stop) = probe_stop.get() {
                        println!("probe worker {}", stop.elapsed().as_secs_f64() * 1000.0);
                    }""")
insert("game.rs", "    if game.phase != Phase::Computing {", """
    if jobs.solution.is_some() && game.phase != Phase::Computing {
        if let Some(stop) = STOP.lock().unwrap().as_ref().and_then(|stamp| stamp.get()) {
            println!("probe detach {}", stop.elapsed().as_secs_f64() * 1000.0);
        }
    }""")
