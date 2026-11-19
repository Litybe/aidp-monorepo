import sys,os
from PIL import Image
OUT=r'D:/AIDP/art-trials/GH-498-opus'
tags=[('climbUp','climbUp_v2',[0,1,2,3,4,5]),('ladderIdle','ladderIdle_v2',[0,3]),('climbDown','climbDown_v2',[0,1,2,3,4,5])]
def emit(form,tag,frames):
    d=f'{OUT}/{form}/{tag}';os.makedirs(d,exist_ok=True)
    for k,f in enumerate(frames): f.save(f'{d}/{tag}_{k+1}.png')
    s=Image.new('RGBA',(32*len(frames),32),(0,0,0,0))
    for k,f in enumerate(frames): s.paste(f,(k*32,0))
    s.save(f'{OUT}/{form}/{tag}_strip_x1.png'); s.resize((s.width*4,128),0).save(f'{OUT}/{form}/{tag}_strip_x4.png')
    for bg,name in [((0x21,0x18,0x1b),'bg21181B')]:
        b=Image.new('RGBA',s.size,bg+(255,));b.alpha_composite(s);b.resize((s.width*4,128),0).save(f'{OUT}/{form}/{tag}_strip_x4_{name}.png')
if __name__=='__main__':
    for tag,src,idx in tags:
        fr=[Image.open(f'{OUT}/work/raw/{src}/frame_{i:03d}.png').convert('RGBA').crop((8,8,40,40)) for i in idx]
        emit('light',tag,fr)

def gif(frames,path,ms=83):
    fr=[f.copy() for f in frames]
    fr[0].save(path,save_all=True,append_images=fr[1:],duration=ms,loop=0,disposal=2)
