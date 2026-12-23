"""Local-only integration test. No input video is committed or distributed."""
from pathlib import Path
import argparse, json, os, subprocess as sp, shutil, tempfile, hashlib, sys
SHA="de1b3c28392a47936d635521a2da5c8c06394a228ebd6d5bb57e9fc10762647d"
def check(ok,msg):
    if not ok: raise RuntimeError(msg)
def digest(f):
    with open(f,'rb') as fd:return hashlib.file_digest(fd,'sha256').hexdigest()
def run(pkg,fixture,root,mode):
    folder=root/mode
    folder.mkdir()
    source=folder/'film2.mp4'
    shutil.copyfile(fixture,source)
    env=dict(os.environ,LOCALAPPDATA=str(root/'local'))
    env.pop('AV1VAULT_VMAF',None)
    exe=pkg/'AV1Vault-Express.exe'
    with (folder/'log.txt').open('wb') as log:
        r=sp.run([exe,'--cli','--lang','en','--mode',mode,source],env=env,stdout=log,stderr=sp.STDOUT,timeout=1500)
    check(r.returncode==0,f'{mode} rc={r.returncode}. See {folder}/log.txt')
    reports=list((folder/'AV1Vault-Express'/'.reports').glob('*.json'))
    check(len(reports)==1,'missing report')
    j=json.loads(reports[0].read_text('utf8'))
    out=Path(j['output'])
    mult=2 if mode in ('interp','both') else 1
    n=1200*mult-(mult-1)
    check(j['status']=='completed' and j['source_frames']==1200,'visible frame count or verification failed')
    check(j['effective'].get('source_decode')=='ffmpeg_visible_y4m_v1','missing fallback')
    check(j['output_frames']==j['verification']['decoded_frames']==n,'wrong output length')
    check(j['output_rate']==f'{30*mult}/1','wrong output rate')
    check(digest(source)==SHA and digest(out)==j['output_sha256'],'file hash mismatch')
    ff=pkg/'bin/ffmpeg.exe'
    def audio(f):
        return sp.check_output([ff,'-v','error','-nostdin','-i',f,'-map','0:a:0','-c','copy','-f','hash','-hash','SHA256','-'])
    check(audio(source)==audio(out),'changed audio')
    def frames(f,step):
        data=sp.check_output([ff,'-v','error','-nostdin','-i',f,'-vf',f'select=not(mod(n\\,{step})),scale=160:90:flags=area,format=gray','-frames:v','36','-fps_mode','passthrough','-f','rawvideo','-'])
        check(len(data)==36*14400,'incomplete opening')
        return [data[k:k+14400] for k in range(0,len(data),14400)]
    a,b=frames(source,1),frames(out,mult)
    def mae(off):
        return sum(abs(x-y) for i in range(17) for x,y in zip(a[i+off],b[i]))/(17*14400)
    start,skipped=mae(0),mae(17)
    print(mode,n,'opening MAE',round(start,3),'vs shifted',round(skipped,3),'audio identical',flush=True)
    check(start<skipped and start<10,'opening mismatch')
if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('package',type=Path)
    ap.add_argument('--fixture',type=Path,default=Path(__file__).resolve().parents[1]/'package/fixtures/film2.mp4')
    ap.add_argument('--modes',nargs='+',choices=['compress','interp','upscale','both'],default=['compress','interp'])
    args=ap.parse_args()
    check(digest(args.fixture)==SHA,'not the pinned film2 fixture')
    root=Path(tempfile.mkdtemp(prefix='film2-',dir=Path.cwd()))
    print(root,flush=True)
    for mode in args.modes:run(args.package.resolve(),args.fixture,root,mode)
    print('PASS',flush=True)

