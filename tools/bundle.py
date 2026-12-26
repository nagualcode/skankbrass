"""Stage a single-format Cargo build for macOS or Linux."""
import argparse
from pathlib import Path
import plistlib
import shutil
import tomllib

p = argparse.ArgumentParser()
p.add_argument('kind', choices=['component', 'vst3', 'linux'])
p.add_argument('library', type=Path)
p.add_argument('--out', type=Path, default=Path('target/bundles'))
args = p.parse_args()
config = tomllib.loads(Path('truce.toml').read_text())
plugin = config['plugin'][0]
vendor = config['vendor']
name = plugin['name']
version = tomllib.loads(Path('Cargo.toml').read_text())['package']['version']
linux = args.kind == 'linux'
suffix = 'vst3' if linux else args.kind
dest = args.out / (name + '.' + suffix) / 'Contents'
bin_dir = dest / ('x86_64-linux' if linux else 'MacOS')
bin_dir.mkdir(parents=True, exist_ok=True)
exe = bin_dir / (name + '.so' if linux else name)
shutil.copyfile(args.library, exe)
exe.chmod(0o755)
resources = dest / 'Resources'
resources.mkdir(exist_ok=True)
for there, here in (('LICENSE', 'LICENSE.txt'), ('assets/OFL.txt', 'lettering-OFL.txt'), ('docs/TRUCE-MIT.txt', 'truce-MIT.txt')):
    shutil.copyfile(there, resources / here)
if not linux:
    properties = dict(
        CFBundleName=name,
        CFBundleExecutable=name,
        CFBundleIdentifier='.'.join([vendor['id'], plugin['bundle_id'], suffix]),
        CFBundleVersion=version,
        CFBundleShortVersionString=version,
        CFBundleInfoDictionaryVersion='6.0',
        CFBundlePackageType='BNDL',
    )
    if suffix == 'component':
        properties['AudioComponents'] = [dict(
            type='aumu', subtype=plugin['fourcc'], manufacturer=vendor['au_manufacturer'],
            name=vendor['name'] + ': ' + name, description=plugin['description'],
            sandboxSafe=True, factoryFunction='TruceAUFactory', tags=[plugin['au_tag']],
            version=sum(int(n) << shift for n, shift in zip(version.split('.'), [16, 8, 0]))
        )]
    (dest / 'Info.plist').write_bytes(plistlib.dumps(properties))
print(dest.parent)
