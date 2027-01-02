// The stage shows use the same scene beats.
fn wait(seconds) { `Wait(seconds: ${seconds})` }
fn release(seconds) { `CameraRelease(seconds: ${seconds})` }
fn sound(cue) { `Sound(cue: "${cue}")` }
fn run(line) { `Command(line: "${line}")` }
