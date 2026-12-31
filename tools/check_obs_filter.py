"""Draws one picture through the built OBS filter, in OBS itself, and checks that it drew a CRT.

    python tools/check_obs_filter.py DRIVER PLUGIN FOLDER

DRIVER is ports/obs's headless test driver and PLUGIN the filter. FOLDER holds the filter's data
in `data`, as `crtsim obs-plugin-data` writes it. The filter is compared with the renderer, pixel
by pixel, by crates/crtsim-ports/tests/obs_parity.rs on Linux; this shows that the filter loads,
that its shaders compile and that they draw, on a system where that test is not run.
"""
import subprocess
import sys
from pathlib import Path

WIDTH, HEIGHT = 256, 224
driver, plugin, folder = (Path(argument).resolve() for argument in sys.argv[1:])
for look in sorted((folder / 'data' / 'looks').glob('*.json')):
    # Left half white, right half black.
    row = b'\xff' * (WIDTH // 2 * 4) + b'\x00\x00\x00\xff' * (WIDTH // 2)
    (folder / 'input.rgba').write_bytes(row * HEIGHT)
    run = subprocess.run([driver, plugin, folder / 'data', look, folder / 'output.rgba', '0.0166667',
                          str(WIDTH), str(HEIGHT), '8', folder / 'input.rgba'],
                         # The look names its colour table beside it.
                         cwd=look.parent, capture_output=True, text=True, errors='replace')
    log = run.stdout + run.stderr
    complaints = [line for line in log.splitlines() if line.startswith('error:') or '[crtsim-renderer]' in line]
    if run.returncode or complaints:
        raise SystemExit(f'{look.name}: exit {run.returncode}\n{log}')
    drawn = (folder / 'output.rgba').read_bytes()

    def at(x, y):
        return sum(drawn[(y * WIDTH + x) * 4:][:3]) / 3
    corner, white, black = at(1, 1), at(WIDTH // 4, HEIGHT // 2), at(WIDTH * 3 // 4, HEIGHT // 2)
    print(f'{look.name}: corner {corner:.0f}, white {white:.0f}, black {black:.0f}')
    if not (corner < 60 and white > 150 and white - black > 100):
        raise SystemExit('That is not a white half and a black half on a CRT')
