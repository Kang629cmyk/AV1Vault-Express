"""Run with a NEW scratch directory and the packaged bin directory. Requires libx264."""
from pathlib import Path
import subprocess as sp,json,sys

def main():
    D=Path(sys.argv[1]).resolve()
    D.mkdir(exist_ok=False)
    ff,fp=[str(Path(sys.argv[2]).resolve()/(x+'.exe')) for x in ('ffmpeg','ffprobe')]
    def make(name,*args):
        p=D/name
        sp.run([ff,'-v','error','-nostdin',*args,p],check=True)
        return p
    def info(p):
        j=json.loads(sp.check_output([fp,'-v','error','-count_frames','-show_streams','-of','json',p]))['streams'][0]
        print(p.name,*[j.get(k) for k in ('duration','r_frame_rate','nb_frames','nb_read_frames','has_b_frames')],flush=True)
        return j
    def video(name,fps,b):
        return make(name,'-f','lavfi','-i',f'testsrc2=size=768x384:rate={fps}','-frames:v','638','-c:v','libx264','-preset','veryfast','-bf',str(b),'-g','120','-sc_threshold','0','-crf','17')
    m=video('source.mkv',30,0)
    info(make('remux.mp4','-i',m,'-c','copy'))
    for r,label in [(30,'30'),('24000/1001','24')]:
        v=video('orig'+label+'.mp4',r,3)
        info(make('cut'+label+('_SBS' if label=='30' else '')+'.mp4','-ss','0.7','-i',v,'-t','12.0','-c','copy'))
    def hashes(p,seek=None):
        args=[] if seek is None else ['-ss',f'{seek:.6f}']
        data=sp.check_output([ff,'-v','error',*args,'-i',p,'-map','0:v:0','-frames:v','638' if seek is None else '3','-fps_mode','passthrough','-f','framemd5','-'])
        return [line.split(b',')[-1] for line in data.splitlines() if not line.startswith(b'#')]
    p=D/'remux.mp4'
    base=hashes(p)
    for n in (151,302,453):
        old=base.index(hashes(p,n/30)[0])
        print(n, old, flush=True)
        if n==151 and old!=152: raise RuntimeError('fixture no longer reproduces original seek error')
        if hashes(p,(n-.5)/30)!=base[n:n+3]: raise RuntimeError('misaligned seek')
    def verify(j,count):
        a=j['quality_audit']
        if not (j['status']=='completed' and a['sample_seek']=='midpoint' and a['final_samples_pass']
                and j['verification']['decoded_frames']==j['output_frames']==count
                and len(a['final_output_clips'])==3):
            raise RuntimeError('failed verification')
        print(count, a['mean'], 'attempts', len(a['attempts']), flush=True)

    import os
    for file,mode in [('remux.mp4','compress'),('cut24.mp4','compress'),('cut30_SBS.mp4','interp')]:
        with open(D/(file+'.log'),'wb') as log:
            rc=sp.run([Path(ff).parents[1]/'AV1Vault-Express.exe','--cli','--lang','en','--mode',mode,D/file],stdout=log,stderr=sp.STDOUT,env=dict(os.environ,LOCALAPPDATA=str(D/'local')),timeout=600).returncode
        print(file,rc,flush=True)
        if rc: raise RuntimeError(file)
        report,=(D/'AV1Vault-Express'/'.reports').glob(Path(file).stem+'.*.json')
        j=json.loads(report.read_text('utf8'))
        count=int(info(D/file)['nb_read_frames'])
        if j['source_frames']!=count: raise RuntimeError('missing input frames')
        if file.startswith('cut') and j['effective'].get('source_decode')!='ffmpeg_visible_y4m_v1':
            raise RuntimeError('preroll not detected')
        if 'SBS' in file and j['effective']['layout']!='sbs': raise RuntimeError('missing VR split')
        verify(j,count if mode=='compress' else count*2-1)
        if file=='remux.mp4' and len(j['quality_audit']['attempts'])!=1:
            raise RuntimeError('unexpected retry')

if __name__ == '__main__':
    main()
