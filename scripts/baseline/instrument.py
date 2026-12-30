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
insert("game.rs", "/// Building the tables",
       "pub static STOP: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);")
insert("actions.rs", "                let guided = coach.is_guiding();", """
                assert_eq!(game.phase, Phase::Computing);
                *game::STOP.lock().unwrap() = Some(std::time::Instant::now());""")
insert("game.rs", "                    Found::Turns(solution.turns", """
                    if let Some(stop) = STOP.lock().unwrap().take() {
                        println!("probe worker {}", stop.elapsed().as_secs_f64() * 1000.0);
                    }""")
insert("game.rs", "    if game.phase != Phase::Computing {", """
    if jobs.solution.is_some() && game.phase != Phase::Computing {
        if let Some(stop) = *STOP.lock().unwrap() {
            println!("probe detach {}", stop.elapsed().as_secs_f64() * 1000.0);
        }
    }""")
