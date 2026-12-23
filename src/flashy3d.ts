/** Flashy in 3D: one hidden WebGL canvas draws every Flashy on the page, and copies him to a small canvas.
 *  He is drawn from round shapes in the shader below, so there is no model file and no 3D library.
 *  No WebGL, a software renderer, a slow PC or "less motion": then the app shows a still picture (assets/flashy). */
const VS = "attribute vec2 a;varying vec2 v;void main(){v=a;gl_Position=vec4(a,0.,1.);}";
const FS = `precision highp float; varying vec2 v;
uniform mat3 R; uniform vec3 HL,HR,EL,ER,FL,FR; uniform vec4 body; /* lean, y, squash, headtilt */
uniform vec4 face; /* mouth: curve, open, width, shift */ uniform vec4 eye; /* look x,y, eyelid, brow height */ uniform vec2 brow; uniform float matte,dark,glow,px; uniform vec2 B[10];
float smin(float a,float b,float k){float h=max(k-abs(a-b),0.)/k;return min(a,b)-h*h*k*.25;}
float rb2(vec2 p,vec2 s,float r){vec2 q=abs(p)-s+r;return length(max(q,0.))+min(max(q.x,q.y),0.)-r;}
float rb3(vec3 p,vec3 s,float r){vec3 q=abs(p)-s+r;return length(max(q,0.))+min(max(q.x,max(q.y,q.z)),0.)-r;}
float cap(vec3 p,vec3 a,vec3 b,float r){vec3 q=p-a,c=b-a;return length(q-c*clamp(dot(q,c)/dot(c,c),0.,1.))-r;}
float ell(vec3 p,vec3 r){float k=length(p/r),l=length(p/(r*r));return k*(k-1.)/l;}
float bolt(vec2 p){float d=dot(p-B[0],p-B[0]),s=1.;for(int i=0;i<10;i++){vec2 a=B[i],b;if(i==0)b=B[9];else b=B[i-1];vec2 e=b-a,w=p-a,q=w-e*clamp(dot(w,e)/dot(e,e),0.,1.);d=min(d,dot(q,q));bvec3 c=bvec3(p.y>=a.y,p.y<b.y,e.x*w.y>e.y*w.x);if(all(c)||all(not(c)))s=-s;}return s*sqrt(d);}
vec3 toBody(vec3 p){p.y-=body.y;float s=body.z;p.y=(p.y+1.05)/s-1.05;p.xz*=sqrt(s);float a=body.x,c=cos(a),n=sin(a);p.y+=1.05;p.xy=mat2(c,-n,n,c)*p.xy;p.y-=1.05;return p;}
float shell(vec3 q){float d=smin(rb2(q.xy,vec2(.25,.94),.13),rb2(q.xy-vec2(.22,-.05),vec2(.16,.34),.13),.18);vec2 w=vec2(d,abs(q.z)-.19+.055*dot(q.xy,q.xy)*.8);return min(max(w.x,w.y),0.)+length(max(w,0.))-.265;}
float shoe(vec3 p,float s){p.x*=s;float a=ell(p-vec3(.03,-.03,.12),vec3(.235,.21,.35));a=smin(a,length(p-vec3(0.,.09,-.03))-.155,.12);return max(a,-p.y-.09);}
float sole(vec3 p,float s){p.x*=s;return rb3(p-vec3(.03,-.125,.12),vec3(.222,.058,.325),.055);}
float hand(vec3 p,vec3 e,vec3 h,float s){vec3 d=normalize(h-e),t=normalize(cross(d,vec3(0.,0.,1.))+vec3(0.,.001,0.));vec3 q=p-h-d*.07;float a=ell(vec3(dot(q,t),dot(q,d),dot(q,cross(d,t))),vec3(.165,.18,.135));a=smin(a,cap(p,h,h+t*s*.185+d*.10,.058),.07);return a;}
/* materials: 0 body 1 plug 2 limb 3 glove 4 shoe 5 sole 6 eye 7 brow 8 bolt 9 cuff 10 collar */
vec2 u(vec2 a,vec2 b){return a.x<b.x?a:b;}
vec2 map(vec3 p){vec3 q=toBody(p);vec2 r=vec2(shell(q),0.);
  float pl=rb3(q-vec3(0.,1.46,0.),vec3(.335,.34,.155),.045);if(pl<.5){vec2 h=vec2(abs(q.x)-.15,q.y-1.55);pl=max(pl,-max(rb2(h,vec2(.085,.075),.02),.125-abs(q.z)));}r=u(r,vec2(pl,1.));
  r=u(r,vec2(rb3(q-vec3(0.,1.165,0.),vec3(.40,.055,.24),.05),10.));
  r=u(r,vec2(rb3(q-vec3(-.512,-.1,0.),vec3(.045,.26,.10),.04),10.));
  float f=bolt(q.xy);r=u(r,vec2(max(f,max(abs(q.z)-.468+.03*dot(q.xy,q.xy),.2-q.z))*.9-.008,8.));
  vec3 e=q-vec3(0.,.53,.405);e.x=abs(e.x)-.192;r=u(r,vec2(ell(e,vec3(.172,.222,.115)),6.));
  vec3 b=q-vec3(0.,.87+eye.w,.435);float sx=sign(b.x);b.x=abs(b.x)-.20;b.y-=(sx>0.?brow.x:-brow.y)*b.x*(sx>0.?1.:-1.);r=u(r,vec2(cap(b,vec3(-.095,0.,0.),vec3(.095,0.,-.01),.034),7.));
  vec3 sl=vec3(-.47,.02,.02),sr=vec3(.57,.02,.02);
  float a=min(smin(cap(q,sl,EL,.088),cap(q,EL,HL,.082),.05),smin(cap(q,sr,ER,.088),cap(q,ER,HR,.082),.05));
  a=min(a,min(cap(p,vec3(-.19,-1.0+body.y,0.),FL+vec3(0.,.12,-.02),.095),cap(p,vec3(.19,-1.0+body.y,0.),FR+vec3(0.,.12,-.02),.095)));r=u(r,vec2(a,2.));
  r=u(r,vec2(min(hand(q,EL,HL,-1.),hand(q,ER,HR,1.)),3.));
  vec3 dl=normalize(HL-EL),dr=normalize(HR-ER);r=u(r,vec2(min(cap(q,HL-dl*.105,HL-dl*.075,.112),cap(q,HR-dr*.105,HR-dr*.075,.112)),9.));
  r=u(r,vec2(min(shoe(p-FL,-1.),shoe(p-FR,1.)),4.));r=u(r,vec2(min(sole(p-FL,-1.),sole(p-FR,1.)),5.));return r;}
float sb(vec2 p,vec2 c,vec2 s,float b){vec2 d=abs(p-c)-s;return(1.-smoothstep(-b,b,d.x))*(1.-smoothstep(-b,b,d.y));}
vec3 env(vec3 r){vec3 c=mix(vec3(.10,.12,.18),vec3(.62,.70,.84),smoothstep(-.8,.9,r.y));c+=vec3(1.,1.,1.)*2.8*sb(r.xy,vec2(-.45,.60),vec2(.22,.17),.09)*step(-.2,r.z);c+=vec3(.25,.52,1.)*2.2*sb(r.xy,vec2(.88,.05),vec2(.08,.55),.10);c+=vec3(.2,.8,1.)*1.0*sb(r.xy,vec2(-.93,-.2),vec2(.05,.4),.09);return c;}
void main(){vec2 s=v*2.28;vec3 ro=vec3(s*.72,9.),rd=normalize(vec3(s*.28,-9.)*1.);ro=vec3(0.,.16,0.)+ro;
  /* the camera turns around Flashy */ vec3 o=ro*R,d=rd*R;float t=6.6,m=-1.,near=1e3,tn=t;vec2 h;
  for(int i=0;i<72;i++){h=map(o+d*t);if(h.x<near){near=h.x;tn=t;}if(h.x<.0012){m=h.y;break;}t+=h.x*.88;if(t>11.6)break;}
  float cover=m>=0.?1.:1.-smoothstep(0.,px*1.6,near);
  /* shadow on the floor */ vec3 g0=ro+rd*((-1.955-ro.y)/rd.y);vec4 gs=vec4(0.);{vec2 w=vec2((s.x-body.x*.5)*1.1,(s.y+2.12)*7.);float k=exp(-dot(w,w)*1.15);gs=vec4(vec3(.03,.07,.18),k*(dark>.5?.55:.26)*(1.-clamp((min(FL.y,FR.y)+1.76)*.9,0.,.7)));}
  if(cover<.004){gl_FragColor=vec4(gs.rgb*gs.a,gs.a);return;}
  float hit=step(0.,m);if(m<0.){t=tn;h=map(o+d*t);m=h.y;}
  vec3 p=o+d*t;vec2 e=vec2(1.,-1.)*.0014;vec3 n=normalize(e.xyy*map(p+e.xyy).x+e.yyx*map(p+e.yyx).x+e.yxy*map(p+e.yxy).x+e.xxx*map(p+e.xxx).x);
  vec3 N=R*n,V=-rd,r=reflect(-V,N),L=normalize(vec3(-.5,.75,.75)),l=L*R;vec3 q=toBody(p);
  float ao=0.;{float k=1.;for(int i=1;i<5;i++){float y=.055*float(i);ao+=(y-map(p+n*y).x)*k;k*=.72;}ao=clamp(1.-1.5*ao,0.,1.);}
  float sh=1.;{float y=.05;for(int i=0;i<16;i++){float z=map(p+n*.012+l*y).x;sh=min(sh,9.*z/y);y+=clamp(z,.03,.22);if(z<.001||y>2.2)break;}sh=clamp(sh,0.,1.);sh=.35+.65*sh;}
  float di=max(dot(N,L),0.)*sh,wrap=.5+.5*dot(N,L),fr=max(1.-max(dot(N,V),0.),0.)*mix(.7,1.,hit),f=min(pow(fr,4.),.55),sp=pow(max(dot(r,L),0.),60.);vec3 E=env(r),c;float gl=1.-matte*.85;
  vec3 sky=mix(vec3(.45,.5,.62),vec3(1.05,1.08,1.15),.5+.5*N.y);
  #define SOFT(col,k) (col*(sky*.62*ao+vec3(1.05,1.02,.98)*di*.95)+E*(.04+.5*f)*(k)*ao+vec3(sp*.5*(k)))
  if(m<.5){vec3 a=mix(vec3(.034,.036,.041),vec3(.046,.048,.054),clamp(q.y*.5+.5,0.,1.));
  c=a*(sky*.7*ao+vec3(1.7)*di)+E*.02*ao+mix(vec3(.10,.11,.13),vec3(.30,.33,.38),dark)*min(pow(fr,2.2),.7);
  if(q.z>.2){float b=bolt(q.xy);c+=vec3(.05,.45,1.)*exp(-max(b,0.)*11.)*(.20+.45*glow);
  /* cheeks */ vec2 w=vec2(abs(q.x)-.345,q.y-.262);c+=vec3(.75,.22,.38)*.42*smoothstep(.085,.015,length(w*vec2(.8,1.2)));
  /* mouth */ vec2 k=vec2(q.x-face.w,q.y-.225);float wd=face.z,x=k.x/wd,up=face.x*(x*x-.5)*.085,lo=up-face.y*.21*max(1.-x*x,0.);float ins=max(max(k.y-up,lo-k.y),abs(k.x)-wd);
  vec2 en=vec2(max(abs(k.x)-wd,0.),k.y-clamp(k.y,min(lo,up),up));float ld=length(en)-.021;vec3 inn=mix(vec3(.30,.03,.09),vec3(.98,.42,.50),smoothstep(.02,-.01,length((k-vec2(0.,lo-.02))*vec2(.75,1.))-.105));inn=mix(inn,vec3(1.),smoothstep(-.052,-.045,k.y-up)*step(.45,face.y)*step(abs(x),.8));
  c=mix(c,vec3(.93,.96,1.)*(.55+.5*wrap),smoothstep(px,-px,ld));c=mix(c,inn*(.55+.5*wrap),step(.04,face.y)*smoothstep(px,-px,ins+.004));}}
  else if(m<1.5){float br=fract(sin(floor(q.y*170.)*12.9)*437.5)*.05;c=vec3(.70,.74,.80)*(.34*ao+.62*di)+E*(.46+br)*ao;if(abs(q.z)<.15&&abs(abs(q.x)-.15)<.09&&abs(q.y-1.55)<.08)c=vec3(.03,.045,.08);}
  else if(m<2.5)c=SOFT(vec3(.05,.052,.058),.12)+vec3(.3,.33,.38)*f*dark;
  else if(m<3.5)c=SOFT(mix(vec3(.02,.50,.92),vec3(.10,.80,1.),clamp(N.y*.5+.55,0.,1.)),.55*gl+.15)+vec3(.0,.10,.16)*(1.-wrap);
  else if(m<4.5){vec3 a=vec3(.035,.27,.88);vec3 z=p-(p.x<0.?FL:FR);a=mix(a,vec3(.92,.96,1.),smoothstep(.012,-.004,abs(abs(z.y-.115)-.028)-.011)*step(.02,z.z)*step(z.z,.24)*step(abs(z.x),.115));c=SOFT(a,.8*gl+.15);}
  else if(m<5.5)c=SOFT(vec3(.88,.92,.98),.3);
  else if(m<6.5){vec2 k=q.xy-vec2(q.x<0.?-.192:.192,.53);vec2 z=k-eye.xy*vec2(.055,.07)-vec2(q.x<0.?.022:-.022,-.012);float pr=length(z*vec2(1.08,1.));
  c=vec3(.97,.985,1.)*(.56+.30*ao*sky.z*.8+.34*di);vec3 iris=mix(vec3(.02,.20,.75),vec3(.10,.78,1.),smoothstep(.06,-.12,z.y));c=mix(c,iris*(.8+.3*di),smoothstep(px,-px,pr-.122));c=mix(c,vec3(.012,.018,.04),smoothstep(px,-px,pr-.084));c=mix(c,vec3(.01,.05,.2),smoothstep(px*1.5,0.,abs(pr-.122)-.006)*.8);
  c=mix(c,vec3(1.),smoothstep(px,-px,length(z-vec2(-.038,.05))-.032));c=mix(c,vec3(.85,.95,1.),smoothstep(px,-px,length(z-vec2(.042,-.047))-.015));c+=E*(.02+.35*f)*.6;
  float lid=.25-eye.z*.5+(q.x<0.?-1.:1.)*k.x*(brow.x+brow.y)*-.0;float ld=k.y-lid-k.x*k.x*1.2*(eye.z>.6?-1.:.4);vec3 lc=mix(vec3(.05,.052,.058),vec3(.12,.125,.14),wrap);c=mix(c,vec3(.0,.01,.04),smoothstep(.03,.0,abs(ld))*step(.02,eye.z)*.6);c=mix(c,lc,smoothstep(-px,px,ld)*step(.02,eye.z));if(eye.z>.93)c=mix(c,vec3(.85,.93,1.),smoothstep(px,-px,abs(k.y+.03-k.x*k.x*2.4)-.016)*step(abs(k.x),.12));}
  else if(m<7.5)c=SOFT(vec3(.15,.72,1.),.35);
  else if(m<8.5){float k=clamp((q.y+1.0)/1.0+q.x*.3,0.,1.);vec3 a=mix(vec3(.05,.30,1.),vec3(.10,.84,1.),k);c=a*(.78+.25*wrap+.45*glow)+E*(.06+.4*f)*gl;}
  else if(m<9.5)c=SOFT(vec3(.93,.96,1.),.3);
  else c=vec3(.05,.052,.058)*(sky*ao+vec3(1.3)*di)+E*(.02+.08*f);
  c=c/(1.+max(max(c.r,max(c.g,c.b))-1.,0.)*.7);c=pow(clamp(c,0.,1.),vec3(.88));
  float al=cover;gl_FragColor=vec4(c*al+gs.rgb*gs.a*(1.-al),al+gs.a*(1.-al));}`;

export type Mood = "happy" | "wave" | "think" | "sad" | "cheer" | "sleep";
type Pose = { hl: number[]; hr: number[]; face: number[]; look: number[]; lid: number; brow: number[]; lean: number; y: number };
/** Hands, mouth, eyes and brows for each mood */
const POSE: Record<Mood, Pose> = {
  happy: { hl: [-0.96, -.52, .18], hr: [1.05, -.50, .18], face: [1, .70, .165, 0], look: [0, 0], lid: 0, brow: [-.12, -.12, .02], lean: 0, y: 0 },
  wave: { hl: [-0.94, -.55, .16], hr: [1.20, .74, .22], face: [1, .90, .185, 0], look: [.15, .1], lid: 0, brow: [-.16, -.16, .05], lean: .05, y: 0 },
  think: { hl: [-0.78, -.62, .30], hr: [0.28, -.06, .74], face: [-.25, 0, .10, -.10], look: [.85, .85], lid: .12, brow: [.30, -.25, .02], lean: -.06, y: 0 },
  sad: { hl: [-0.76, -.80, .16], hr: [0.84, -.80, .16], face: [-1.15, 0, .14, 0], look: [0, -.55], lid: .28, brow: [-.50, -.50, -.01], lean: 0, y: -.05 },
  cheer: { hl: [-1.00, 1.02, .18], hr: [1.10, 1.02, .18], face: [1, 1.0, .19, 0], look: [0, .25], lid: 0, brow: [-.2, -.2, .08], lean: 0, y: 0 },
  sleep: { hl: [-0.80, -.72, .22], hr: [0.88, -.72, .22], face: [.35, 0, .09, 0], look: [0, 0], lid: 1, brow: [-.10, -.10, -.03], lean: .10, y: -.04 },
};
/** The Flashr F, upright on his belly */
const F = [[237.7, 264.5], [292.8, 264.5], [286.6, 285.3], [260.6, 285.3], [256.4, 301.9], [284.5, 301.9], [232.5, 395.5], [245, 323.8], [223.2, 323.8], [230.4, 294.2]];
const flat = (p: Pose) => [...p.hl, ...p.hr, ...p.face, ...p.look, p.lid, ...p.brow, p.lean, p.y];

/** An arm is two bones of 0.47: where does the elbow go? */
function elbow(s: number[], h: number[], side: number): number[] {
  const d = h.map((x, i) => x - s[i]), L = Math.min(.92, Math.hypot(...d)), k = Math.sqrt(Math.max(0, .47 * .47 - L * L / 4)), m = s.map((x, i) => x + d[i] / 2); let b = [side * .75, -.75, -.1]; const dl = Math.hypot(...d) || 1, u = d.map((x) => x / dl), dot = b[0] * u[0] + b[1] * u[1] + b[2] * u[2]; b = b.map((x, i) => x - u[i] * dot); const l = Math.hypot(...b) || 1; return m.map((x, i) => x + b[i] / l * k);
}

type Flashy = {
  cv: HTMLCanvasElement; cx: CanvasRenderingContext2D; size: number; mood: Mood; yaw: number; t: number; seed: number; cur: number[]; vel: number[];
  ex: number; ey: number; sp: number; ju: number; hop: number; land: number; vis: boolean; fail: () => void;
};
export type FlashyHandle = { mood: (m: Mood) => void; jump: () => void; dispose: () => void };

let engine: { cv: HTMLCanvasElement; g: WebGLRenderingContext; U: Record<string, WebGLUniformLocation | null> } | null | undefined;
const all = new Set<Flashy>();
let mx = 0, my = 0, last = 0, slow = 0, dark = false, raf = 0, seen = 0;

function start(): typeof engine {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return null;
  const cv = document.createElement("canvas"), g = cv.getContext("webgl", { alpha: true, premultipliedAlpha: true, preserveDrawingBuffer: true });
  if (!g) return null;
  // Without a graphics card the processor would have to draw him: too heavy for a mascot
  const info = g.getExtension("WEBGL_debug_renderer_info");
  if (info && /swiftshader|llvmpipe|softpipe|software|basic render/i.test(String(g.getParameter(info.UNMASKED_RENDERER_WEBGL)))) return null;
  const pr = g.createProgram()!;
  for (const [kind, src] of [[g.VERTEX_SHADER, VS], [g.FRAGMENT_SHADER, FS]] as const) { const s = g.createShader(kind)!; g.shaderSource(s, src); g.compileShader(s); g.attachShader(pr, s); }
  g.linkProgram(pr);
  if (!g.getProgramParameter(pr, g.LINK_STATUS)) return null;
  g.useProgram(pr); g.bindBuffer(g.ARRAY_BUFFER, g.createBuffer()); g.bufferData(g.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), g.STATIC_DRAW);
  const a = g.getAttribLocation(pr, "a"); g.enableVertexAttribArray(a); g.vertexAttribPointer(a, 2, g.FLOAT, false, 0, 0);
  const U: Record<string, WebGLUniformLocation | null> = {};
  for (const n of ["R", "HL", "HR", "EL", "ER", "FL", "FR", "body", "face", "eye", "brow", "matte", "dark", "glow", "px", "B"]) U[n] = g.getUniformLocation(pr, n);
  g.uniform2fv(U.B, new Float32Array(F.flatMap(([x, y]) => [(x - 257) * 0.0058, -(y - 330) * 0.0058 - 0.47])));
  g.uniform1f(U.matte, 1);
  cv.addEventListener("webglcontextlost", stop);
  addEventListener("pointermove", (e) => { mx = e.clientX; my = e.clientY; }, { passive: true });
  return { cv, g, U };
}

/** Give up on 3D: every Flashy becomes a still picture */
function stop() {
  engine = null; cancelAnimationFrame(raf); raf = 0;
  const l = [...all]; all.clear(); l.forEach((f) => f.fail());
}

function draw(f: Flashy, w: number, h: number) {
  const { g, U } = engine!;
  const t = f.t, v = f.cur, mood = f.mood, s = Math.sin, hop = f.hop, bounce = mood === "cheer" ? Math.abs(s(t * 5.2)) : 0;
  const hl = v.slice(0, 3), hr = v.slice(3, 6), face = v.slice(6, 10), look = v.slice(10, 12); let lid = v[12]; const brow = v.slice(13, 16);
  let lean = v[16], y = v[17] + s(t * 2.1) * .018 + bounce * .2 + hop * .38;
  const bl = (t + f.seed) % 4.3; if (mood !== "sleep" && bl < .17) lid = Math.max(lid, s(bl / .17 * Math.PI));
  if (mood === "wave") { hr[0] += s(t * 8) * .17; hr[1] -= Math.abs(s(t * 8)) * .04; lean += s(t * 4) * .015; }
  if (mood === "happy") { hl[1] += s(t * 2.1) * .03; hr[1] += s(t * 2.1 + .5) * .03; }
  if (mood === "cheer") { hl[0] += s(t * 10.4) * .08; hr[0] -= s(t * 10.4) * .08; }
  if (mood === "think") { hr[1] += s(t * 3) * .015; lean += s(t * 1.1) * .02; }
  if (mood === "sleep") lean += s(t * 1.3) * .025;
  let squash = 1 + s(t * 2.1 + 1) * .008 - (mood === "cheer" ? (1 - bounce) ** 4 * .09 : 0) - f.land * .10;
  // The eyes follow the mouse
  const e = mood === "sleep" ? [0, 0] : [Math.max(-1, Math.min(1, look[0] + f.ex * .9)), Math.max(-1, Math.min(1, look[1] - f.ey * .9))];
  const Y = f.yaw + f.ex * .42 + s(t * .8) * .05 + f.sp, X = .07 + f.ey * .14, cy = Math.cos(Y), sy = s(Y), cx = Math.cos(X), sx = s(X);
  const lift = Math.max(0, bounce * .2 + hop * .38 - .02);
  g.clear(g.COLOR_BUFFER_BIT); g.viewport(0, 0, w, h);
  g.uniformMatrix3fv(U.R, false, [cy, sx * sy, -cx * sy, 0, cx, sx, sy, -sx * cy, cx * cy]);
  g.uniform3fv(U.HL, hl); g.uniform3fv(U.HR, hr); g.uniform3fv(U.EL, elbow([-.47, .02, .02], hl, -1)); g.uniform3fv(U.ER, elbow([.57, .02, .02], hr, 1));
  g.uniform3f(U.FL, -.27, -1.76 + lift, .04); g.uniform3f(U.FR, .27, -1.76 + lift, .04);
  g.uniform4f(U.body, lean, y, squash, 0); g.uniform4fv(U.face, face); g.uniform4f(U.eye, e[0], e[1], lid, brow[2]); g.uniform2f(U.brow, brow[0], brow[1]);
  g.uniform1f(U.dark, dark ? 1 : 0); g.uniform1f(U.glow, .5 + .5 * s(t * 1.7)); g.uniform1f(U.px, 4.56 / h * .9);
  g.drawArrays(g.TRIANGLES, 0, 3);
}

function show(f: Flashy) {
  const { cv } = engine!, w = Math.max(2, Math.round(f.size * Math.min(2, devicePixelRatio || 1)));
  if (f.cv.width !== w) f.cv.width = f.cv.height = w;
  // Draw him larger and scale down: smooth edges
  const b = Math.round(w * (w <= 300 ? 2 : 1.5)), x = f.cx;
  if (cv.height < b) cv.width = cv.height = b; // a new canvas is 300 x 150
  draw(f, b, b); x.imageSmoothingQuality = "high"; x.clearRect(0, 0, w, w); x.drawImage(cv, 0, cv.height - b, b, b, 0, 0, w, w);
  if (f.mood === "sleep") for (let i = 0; i < 3; i++) {
    const a = (f.t * 0.35 + i / 3) % 1; x.globalAlpha = Math.sin(a * Math.PI) * 0.9; x.fillStyle = dark ? "#77aeff" : "#0b63e5"; x.font = `700 ${w * (0.07 + a * 0.06)}px Sora, sans-serif`;
    x.fillText("z", w * (0.66 + a * 0.14 + Math.sin(a * 6) * 0.015), w * (0.32 - a * 0.16)); x.globalAlpha = 1;
  }
}

function step(now: number) {
  raf = requestAnimationFrame(step);
  if (now - last < 24) return; // about 30 pictures per second is enough
  const gap = now - last, d = Math.min(0.05, gap / 1000); last = now;
  dark = document.documentElement.dataset.theme === "dark";
  let any = false;
  for (const f of all) {
    if (!f.vis) continue;
    any = true; f.t += d;
    const to = flat(POSE[f.mood]);
    for (let i = 0; i < to.length; i++) { f.vel[i] += ((to[i] - f.cur[i]) * 150 - f.vel[i] * 17) * d; f.cur[i] += f.vel[i] * d; }
    const r = f.cv.getBoundingClientRect(), lim = (v: number) => Math.max(-1, Math.min(1, v)), k = Math.min(1, d * 6);
    f.ex += ((mx ? lim((mx - r.left - r.width / 2) / (innerWidth * 0.42)) : 0) - f.ex) * k; f.ey += ((my ? lim((my - r.top - r.height * 0.4) / (innerHeight * 0.5)) : 0) - f.ey) * k;
    if (f.ju > 0) { f.ju = Math.max(0, f.ju - d / 0.55); const q = 1 - f.ju; f.hop = Math.sin(f.ju * Math.PI); f.sp = q * q * (3 - 2 * q) * Math.PI * 2; if (!f.ju) { f.sp = 0; f.land = 1; } }
    f.land *= Math.exp(-d * 9);
    show(f);
  }
  // Slower than 15 pictures per second for a while (not counting the start and a paused window): stop
  if (any && gap < 1000 && ++seen > 20) { slow = slow * 0.94 + (gap > 66 ? 0.06 : 0); if (slow > 0.7) stop(); }
}

/** Puts a living Flashy in this canvas. null: show the still picture. "fail" is called when that is needed later on. */
export function addFlashy(cv: HTMLCanvasElement, size: number, mood: Mood, fail: () => void): FlashyHandle | null {
  if (engine === undefined) { try { engine = start(); } catch { engine = null; } }
  const cx = engine && cv.getContext("2d");
  if (!cx) return null;
  const f: Flashy = { cv, cx, size, mood, yaw: -0.34, t: Math.random() * 4, seed: Math.random() * 4, cur: flat(POSE[mood]), vel: new Array(24).fill(0), ex: 0, ey: 0, sp: 0, ju: 0, hop: 0, land: 0, vis: true, fail };
  const io = new IntersectionObserver((l) => { f.vis = l[l.length - 1].isIntersecting; });
  io.observe(cv); all.add(f); show(f);
  if (!raf) { last = performance.now(); raf = requestAnimationFrame(step); }
  return {
    mood: (m) => { f.mood = m; },
    jump: () => { if (!f.ju) f.ju = 1; },
    dispose: () => { io.disconnect(); all.delete(f); if (!all.size) { cancelAnimationFrame(raf); raf = 0; } },
  };
}
