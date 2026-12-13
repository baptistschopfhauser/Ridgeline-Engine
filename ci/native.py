import os, platform, subprocess, tempfile, shutil
from pathlib import Path

root = Path(__file__).resolve().parents[1]
os.chdir(root)
out = root / 'target/evidence'
out.mkdir(parents=True, exist_ok=True)
suffix = '.exe' if os.name == 'nt' else ''
exe = root / ('target/release/openworld-engine' + suffix)

def run(*args, report=None):
    print(*args, flush=True)
    with (out / (report or 'native.log')).open('a', encoding='utf8') as log:
        proc = subprocess.run(args, stdout=log, stderr=subprocess.STDOUT, timeout=600)
    if proc.returncode:
        print((out / (report or 'native.log')).read_text(errors='replace')[-4000:])
        proc.check_returncode()

(out / 'native.log').write_text(platform.platform() + chr(10))
run('rustc','-Vv')
run('cargo','build','--workspace','--release','--frozen')
run('cargo','test','--workspace','--release','--frozen','--','--include-ignored','--test-threads=1')
(out / 'benchmark.txt').write_text(platform.platform() + chr(10))
run('cargo','test','--release','--frozen','measure_editor','--','--ignored','--nocapture',report='benchmark.txt')
with tempfile.TemporaryDirectory() as tmp:
    project = Path(tmp)
    run(exe, '--project', project, '--build-demo')
    player = next((project / 'Builds').glob('Player-*'))
    shutil.copytree(player / 'project-data', project / 'project-data', dirs_exist_ok=True)
    run(exe, '--project', project, '--validate')
    run(exe, '--project', project, '--simulate')
    run(exe, '--project', project, '--smoke')
    run(player / ('Player' + suffix), '--smoke')
    if os.name == 'nt':
        run(exe, '--project', project, '--gpu', '--smoke')
        run(player / ('Player' + suffix), '--gpu', '--smoke')
    shutil.make_archive(str(root / 'target/ci-player'),'zip',player)
print('Native editor, scene and standalone checks passed')

# Scene B must never overwrite Scene A during backup recovery or export.
with tempfile.TemporaryDirectory() as tmp:
    project = Path(tmp)
    run(exe, '--project', project, '--build-demo')
    demo = next((project / 'Builds').glob('Player-*'))
    shutil.copytree(demo / 'project-data', project / 'project-data', dirs_exist_ok=True)
    primary=project / 'project-data/scene.json'
    alternate=primary.with_name('scene-b.json')
    original=primary.read_bytes()
    alternate.with_suffix('.json.bak').write_bytes(original)
    alternate.write_bytes(b'{')
    run(exe,'--project',project,'--recover-b')
    run(exe,'--project',project,'--validate-b')
    run(exe,'--project',project,'--build-b')
    exported=next(p for p in (project / 'Builds').glob('Player-*') if p!=demo)
    run(exported / ('Player'+suffix),'--smoke')
    assert primary.read_bytes()==original
    assert next(alternate.parent.glob('scene-b.json.*.damaged')).read_bytes()==b'{'
print('Independent Scene B recovery and export passed')

with tempfile.TemporaryDirectory() as tmp:
    project = Path(tmp)
    run(exe,'--project',project,'--build-lab')
    lab = next((project / 'Builds').glob('Player-*'))
    run(lab / ('Player'+suffix),'--cpu','--smoke')
    if os.name == 'nt':
        run(lab / 'Player.exe','--gpu','--smoke')
    shutil.make_archive(str(root / 'target/ci-lab'),'zip',lab)
print('Material Lab export passed')

with tempfile.TemporaryDirectory() as tmp:
    project = Path(tmp)
    run(exe,'--project',project,'--build-bay')
    bay = next((project / 'Builds').glob('Player-*'))
    run(bay / ('Player'+suffix),'--cpu','--smoke')
    if os.name == 'nt':
        run(bay / 'Player.exe','--gpu','--smoke')
    shutil.make_archive(str(root / 'target/ci-bay'),'zip',bay)
print('Meridian Bay passed')
with tempfile.TemporaryDirectory() as tmp:
    project = Path(tmp)
    run(exe,'--project',project,'--build-courier')
    bay = next((project / 'Builds').glob('Player-*'))
    run(bay / ('Player'+suffix),'--cpu','--smoke')
    if os.name == 'nt':
        run(bay / 'Player.exe','--gpu','--smoke')
    shutil.make_archive(str(root / 'target/ci-courier'),'zip',bay)
print('Neon Courier passed')
