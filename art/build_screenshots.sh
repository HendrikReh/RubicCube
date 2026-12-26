#!/bin/zsh
# Takes the pictures and the film for the website: art/build_screenshots.sh
# Needs ffmpeg and cwebp (brew install ffmpeg webp). The results go to
# pages/assets. The cubes are random, so look at the pictures before you commit
# them. The display has to stay on meanwhile.
#
#     RAW=folder              keep the originals there
#     CONVERT_ONLY=1          only convert the originals again
#     LAYERS=layers-2         use another moment of the layer-by-layer solve
set -euo pipefail
cd "${0:A:h}/.."
root=$PWD
steps=$root/art/screenshots
out=$root/pages/assets
raw=${RAW:-$(mktemp -d)}

# run STEPS SCORES: lets the app follow the steps in the raw folder.
run() {
    echo "Taking pictures: $1"
    # A lone ~ moves the pointer off the buttons, so that none is highlighted.
    sed 's/^~$/scroll 60 780 0\nwait 0.4/' "$steps/$1.txt" > "$raw/$1.steps"
    cp "$steps/$2.json" "$raw/$1.json"
    (
        cd "$raw"
        RUBIC_SCRIPT=$1.steps RUBIC_SAVE=$raw/$1.json "$root/target/release/rubiccube"
    )
}

if [[ -z ${CONVERT_ONLY:-} ]]; then
    cargo build --release -p rubiccube --features script
    run play scores
    run learn scores
    run patterns fresh
    run turns fresh
    run film fresh
fi

# picture FROM TO [x y width height [scaled width]]
picture() {
    local options=(-quiet -q 86 -m 6 -sharp_yuv)
    [[ $# -gt 2 ]] && options+=(-crop $3 $4 $5 $6)
    [[ $# -gt 6 ]] && options+=(-resize $7 0)
    cwebp $options "$raw/$1.png" -o "$out/$2.webp"
}

mkdir -p "$out"
for name in window hint solved shortest inspection scores about tutorial coach mistake learn demo; do
    picture $name $name
done
picture ${LAYERS:-layers-1} layers
for name in centres edges corners; do
    picture $name $name 60 0 760 760 560
done
for file in "$raw"/pattern-*.png; do
    picture ${file:t:r} ${file:t:r} 144 80 600 600 440
done
for side in r l u d f b; do
    picture turn-$side/00004 turn-$side 20 10 800 800 560
done
picture drag/00022 drag 20 10 800 800 640
picture look/00036 look 20 10 800 800 640

# The film starts and ends with the mixed cube, so the loop does not jump.
ffmpeg -v error -y \
    -framerate 30 -i "$raw/film-solve/%05d.png" \
    -framerate 30 -i "$raw/film-mix/%05d.png" \
    -filter_complex "[0][1]concat=n=2,crop=888:820:0:0,format=yuv420p" \
    -c:v libx264 -preset veryslow -crf 24 -movflags +faststart "$out/solve.mp4"
picture film-solve/00001 solve 0 0 888 820

sips -z 96 96 "$root/art/icon.png" --out "$out/logo.png" > /dev/null
sips -z 180 180 "$root/art/icon.png" --out "$out/apple-touch-icon.png" > /dev/null
echo "Originals: $raw"
