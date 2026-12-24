"""Downloads the photographs of sources.json into assets/vendor/surfaces and compares each with its SHA-256.

    python3 -I tools/surfaces/fetch.py
"""
import hashlib
import json
import pathlib
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
FOLDER = HERE.parents[1] / 'assets' / 'vendor' / 'surfaces'

def main():
    FOLDER.mkdir(parents=True, exist_ok=True)
    for source in json.loads((HERE / 'sources.json').read_text()):
        path = FOLDER / source['file']
        if not path.exists():
            request = urllib.request.Request(source['url'], headers={'User-Agent': 'asset-fetch/1.0'})
            data = urllib.request.urlopen(request, timeout=60).read()
            if hashlib.sha256(data).hexdigest() != source['sha256']:
                raise SystemExit(f"{source['url']} is not the file that was checked")
            path.write_bytes(data)
        elif hashlib.sha256(path.read_bytes()).hexdigest() != source['sha256']:
            raise SystemExit(f'{path} was changed: delete it and start again')
        print('ok', source['file'])

if __name__ == '__main__':
    main()
