import base64
s=open('src.html').read().replace('__FONT__',base64.b64encode(open('onest.woff2','rb').read()).decode())
s=s.replace('html,body{margin:0;background:#101012;','html,body{margin:0;').replace('main{max-width:1120px;margin:0 auto;padding:20px 16px 28px}','main{max-width:1120px;margin:0 auto;padding:4px 0 8px}')
open('volume.html','w').write(s)
t=s.replace("if(location.hash==='#test'){now=10;lastInput=-9;draw()}","if(true){test()}")
t=t.replace('</script></body>','''
function test(){now=10;const v=window.__v,g=document.createElement('div');g.style.cssText='display:grid;grid-template-columns:1fr 1fr;gap:6px;color:#fff;background:#333;font:14px Onest';
document.querySelector('main').replaceChildren(g);
const snap=n=>{draw();const f=document.createElement('div'),i=new Image;i.src=cv.toDataURL('image/jpeg',.9);i.style.width='100%';f.append(n,i);g.append(f)};
v.set(64);v.adv(.12);snap('from clock +120ms');v.adv(1.2);snap('64');v.step(1);
for(const k of[40,40,60,80,120]){v.adv(k/1000);snap('64 to 68, +'+k)}v.adv(1);snap('68');
v.set(100);v.adv(.12);snap('to 100 +120');v.adv(.12);snap('+240');v.adv(.12);snap('+360');v.adv(1.2);snap('100');
v.set(8);v.adv(.25);snap('to 8 +250');v.adv(1.3);snap('8');v.set(0);v.adv(.25);snap('to 0 +250');v.adv(.15);snap('+400');v.adv(1);snap('0');v.set(41);v.adv(1.4);snap('41');for(let k=0;k<4;k++){v.step(1);v.adv(.08)}snap('4 fast presses');v.adv(.12);snap('+120');v.adv(1);snap('settled 56');v.set(76);v.adv(1.4);snap('76');v.set(88);v.adv(1.4);snap('88');v.set(24);v.adv(1.4);snap('24');v.set(4);v.adv(1.4);snap('4');}
</script></body>''')
open('test.html','w').write(t)
