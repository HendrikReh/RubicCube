#!/bin/zsh
# Takes the pictures and the films for the website: art/build_screenshots.sh
# Needs ffmpeg and cwebp (brew install ffmpeg webp) and Google Chrome. The
# results go to pages/assets. The cubes are random, so look at the pictures
# before you commit them. The display has to stay on meanwhile.
#
#     RAW=folder              keep the originals there
#     CONVERT_ONLY=1          only convert the originals again
#     ONLY="play film"        take only these again, with the RAW of a full run
#     LAYERS=layers-2         use another moment of the layer-by-layer solve
#     TURNING=070             use another frame of the film for the link preview
set -euo pipefail
cd "${0:A:h}/.."
root=$PWD
steps=$root/art/screenshots
out=$root/pages/assets
raw=${RAW:-$(mktemp -d)}
mkdir -p "$raw"
raw=${raw:A}

# run STEPS SCORES [FOLDER]: lets the app follow the steps in the raw folder, or
# in one of its own where other steps use the same names for their pictures.
run() {
    [[ -n ${ONLY:-} && " $ONLY " != *" $1 "* ]] && return
    echo "Taking pictures: $1"
    # A lone ~ moves the pointer off the buttons, so that none is highlighted.
    mkdir -p "$raw/${3:-}"
    sed 's/^~$/scroll 60 780 0\nwait 0.4/' "$steps/$1.txt" > "$raw/$1.steps"
    # Keep each run's save and any backups separate when RAW is reused.
    local fixture
    fixture=$(mktemp -d "$raw/$1-save.XXXXXXXX")
    cp -f "$steps/$2.json" "$fixture/save.json"
    (
        cd "$raw/${3:-}"
        RUBIC_SCRIPT="$raw/$1.steps" RUBIC_SAVE="$fixture/save.json" "$root/target/release/rubiccube"
    )
}

if [[ -z ${CONVERT_ONLY:-} ]]; then
    cargo build --release -p rubiccube --features script
    run play scores
    run boards scores
    run tutorial scores
    RUBIC_SCALE=1 run playback fresh
    run learn scores
    run patterns fresh
    run turns fresh
    run film fresh
    run my-cube fresh my-cube
    run my-cube-solve fresh my-cube-solve
    run my-cube-film fresh
fi

# picture FROM TO [x y width height [scaled width]]
picture() {
    local options=(-quiet -q 86 -m 6 -sharp_yuv)
    [[ $# -gt 2 ]] && options+=(-crop $3 $4 $5 $6)
    [[ $# -gt 6 ]] && options+=(-resize $7 0)
    cwebp $options "$raw/$1.png" -o "$out/$2.webp"
}

mkdir -p "$out"
for name in window hint solved shortest inspection scores earlier about progress coach mistake learn demo; do
    picture $name $name
done
picture ${LAYERS:-final-turn} layers
picture my-cube/side my-cube-side
picture my-cube/compare my-cube-compare
picture my-cube-solve/done my-cube-done
for name in centres edges corners; do
    picture $name $name 60 60 760 760 560
done
for file in "$raw"/pattern-*.png; do
    picture ${file:t:r} ${file:t:r} 144 80 600 600 440
done
for side in r l u d f b; do
    picture turn-$side/00004 turn-$side 20 10 800 800 560
done
picture drag/00022 drag 20 10 800 800 640
picture look/00036 look 20 10 800 800 640

# film TO FILTER FROM...: joins folders with pictures into one film.
film() {
    local to=$1 filter=$2 inputs=()
    shift 2
    for folder in $@; do inputs+=(-framerate 30 -i "$raw/$folder/%05d.png"); done
    ffmpeg -v error -y $inputs \
        -filter_complex "$filter,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p" \
        -colorspace bt709 -color_primaries bt709 -color_trc iec61966-2-1 -color_range tv \
        -c:v libx264 -preset veryslow -crf 24 -movflags +faststart "$out/$to.mp4"
}

# The film starts and ends with the mixed cube, so the loop does not jump.
film solve "[0][1]concat=n=2,crop=888:820:0:0" film-solve film-mix
picture film-solve/00001 solve 0 0 888 820
film my-cube "[0]null" film-my-cube
picture film-my-cube/00001 my-cube-turn

# A layer in mid-turn, for the picture that links to the website show.
picture film-solve/00${TURNING:-058} turning 0 0 888 820

sips -z 96 96 "$root/art/icon.png" --out "$out/logo.png" > /dev/null
sips -z 180 180 "$root/art/icon.png" --out "$out/apple-touch-icon.png" > /dev/null
# Chrome sometimes reports an error after it has written the picture.
rm -f "$out/social-preview.png"
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless --hide-scrollbars \
    --window-size=1200,630 --allow-file-access-from-files \
    --screenshot="$out/social-preview.png" "file://${root// /%20}/art/social-preview.html" \
    2> "$raw/chrome.log" || true
[[ -s $out/social-preview.png ]] || { cat "$raw/chrome.log"; exit 1; }
echo "Originals: $raw"
