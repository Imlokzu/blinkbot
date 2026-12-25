#!/bin/zsh
# check_minimal.sh <screen>...: check minimal screens in seconds, without cargo.
# Runs the unit tests of ui/minimal/<screen>.rs with plain rustc and compiles
# ui/minimal/<screen>.slint with the prebuilt Slint interpreter.
# "shell" tests every screen joined together, and system.slint.
set -u
root=${0:A:h:h}
export TMPDIR=${TMPDIR:-/tmp}
checker=${SLINT_CHECK:-/Volumes/Builds/tools/slint-check/check.mjs}
work=$(mktemp -d)
bad=0
for name in "$@"; do
  src=$work/$name.rs
  print -r -- "#![allow(dead_code)]
#[path = \"$root/ui/minimal/motion.rs\"] pub mod motion;
#[path = \"$root/ui/minimal/$name.rs\"] pub mod $name;" > $src
  drawing=$name
  if [[ $name == shell ]]; then
    drawing=system
    print -r -- "#![allow(dead_code)]
#[path = \"$root/ui/minimal/mod.rs\"] mod minimal;" > $src
  fi
  if nice rustc --edition 2024 --test -o $work/$name $src; then
    $work/$name --quiet || bad=1
  else bad=1; fi
  node $checker $root/ui/minimal/$drawing.slint || bad=1
done
rm -rf $work
exit $bad
