"""Add minimal timings to a disposable M8 archive for the paired Mac run."""
import subprocess
from pathlib import Path

root = Path("target/m8-trace")
root.mkdir()
archive = subprocess.check_output([
    "git", "archive", "fd61bed", "Cargo.toml", "Cargo.lock", "LICENSE", ".cargo", "crates"
])
subprocess.run(["tar", "-xf", "-", "-C", root], input=archive, check=True)


def insert(file, anchor, probe):
    path = root / "crates/app/src" / file
    text = path.read_text()
    if text.count(anchor) != 1:
        raise RuntimeError(f"M8 anchor changed in {file}")
    path.write_text(text.replace(anchor, probe + "\n" + anchor))


insert("script.rs", "            let mut frames = std::mem::take",
       '            println!("m8 frames {:?}", script.frames);')
insert("ui/panel.rs", "    let (content, mut scroll)", '    println!("m8 rebuild");')
insert("save.rs", "        let encoded = codec::encode(self);",
       "        let started = std::time::Instant::now();")
insert("save.rs", "    }\n\n    /// Only the completion decides",
       '        println!("m8 write {}", started.elapsed().as_micros());')
