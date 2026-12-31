// Het Flashr-logo als echte 3D-stick. Gewoon WebGL, geen bibliotheek.
type P2 = number[];
export type Logo = { spin(): void; play(): void; stop(): void; dispose(): void };

/** Tekent het logo in het canvas. Geeft null als WebGL ontbreekt. */
export function createLogo(cv: HTMLCanvasElement): Logo | null {
  const g = cv.getContext("webgl", { antialias: true, alpha: true, premultipliedAlpha: true }); if (!g) return null;
  const VS = `attribute vec3 p,n; attribute float m; uniform mat3 R; uniform vec3 O; uniform float asp,plug; varying vec3 vl,vn,vw,vq,vb; varying float vm,vy;
void main(){ vl=p; vq=n; vn=R*n; vb=normalize(R*vec3(0.,1.,0.)); vm=m; vec3 q=p; if(m>.5&&m<1.5) q.y-=(1.-plug)*.86; vy=q.y; vec3 w=R*q+O; vw=w; float z=9.-w.z; gl_Position=vec4(w.x*3.72/asp,w.y*3.72,z*1.02-1.,z); }`;
  const FS = `precision highp float; varying vec3 vl,vn,vw,vq,vb; varying float vm,vy; uniform float t,dark,pulse; uniform vec2 B[10];
float box(vec2 p, vec2 c, vec2 s, float b){ vec2 d=abs(p-c)-s; return (1.-smoothstep(-b,b,d.x))*(1.-smoothstep(-b,b,d.y)); }
float rr(vec2 p, vec2 c, vec2 s, float r){ vec2 q=abs(p-c)-s+r; return length(max(q,0.))+min(max(q.x,q.y),0.)-r; }
float bolt(vec2 p){ float d=dot(p-B[0],p-B[0]), s=1.; for(int i=0;i<10;i++){ vec2 a=B[i], b; if(i==0) b=B[9]; else b=B[i-1]; vec2 e=b-a, w=p-a, q=w-e*clamp(dot(w,e)/dot(e,e),0.,1.); d=min(d,dot(q,q)); bvec3 c=bvec3(p.y>=a.y,p.y<b.y,e.x*w.y>e.y*w.x); if(all(c)||all(not(c))) s=-s; } return s*sqrt(d); }
vec3 env(vec3 r){ vec3 c=mix(vec3(.05,.07,.12),vec3(.30,.36,.46),smoothstep(-.9,.9,r.y));
  c+=vec3(1.,1.,1.02)*1.5*box(r.xy,vec2(-.42,.62),vec2(.30,.20),.30)*step(0.,r.z+.35);
  c+=vec3(.43,.58,.98)*.8*box(vec2(r.x,r.y),vec2(.86,.02),vec2(.10,.62),.22);
  c+=vec3(.55,.68,1.)*.5*box(vec2(r.x,r.y),vec2(-.92,-.25),vec2(.06,.45),.20);
  c+=vec3(.8,.9,1.)*.7*box(r.xy,vec2(.25,-.86),vec2(.5,.06),.08); return c; }
void main(){ vec3 n=normalize(vn); float sd=1.-smoothstep(.15,.6,abs(vq.z)), rib=0.;
  if(vm<.5){ rib=sd*smoothstep(.60,.64,vl.x)*smoothstep(-.43,-.40,vl.y)*smoothstep(.17,.14,vl.y)*smoothstep(.17,.14,abs(vl.z)); n=normalize(n+vb*cos(vl.y*88.)*.75*rib); }   // grip on the thumb side
  vec3 v=normalize(vec3(0.,0.,9.)-vw), r=reflect(-v,n); float nv=max(dot(n,v),0.), f=pow(1.-nv,5.); vec3 e=env(r), c;
  float key=max(dot(n,normalize(vec3(-.45,.75,.7))),0.);
  if(vm<.5){ float d=bolt(vl.xy)*step(.5,abs(vq.z)); vec3 base=mix(vec3(.034,.038,.050),vec3(.040,.045,.058),dark);
    vec2 gr=floor((vl.xy+vl.zz*vec2(1.,.37))*85.); c=base*(.42+1.55*key)+vec3(.80,.87,1.)*pow(max(dot(n,normalize(vec3(-.35,.6,1.)+v)),0.),14.)*.075+e*(.018+.30*f);   // matt plastic
    c+=(fract(sin(dot(gr,vec2(12.9,78.2)))*43758.5)-.5)*.014*nv; float edge=smoothstep(.10,.45,abs(vq.z))*smoothstep(.985,.70,abs(vq.z)), hi=max(dot(n,normalize(vec3(-.55,.62,.75)+v)),0.), lo=max(dot(n,normalize(vec3(.8,-.1,.55)+v)),0.);
    c+=vec3(.86,.91,1.)*(pow(hi,42.)*.30+pow(hi,9.)*.07)*(.35+.65*max(edge,sd)); c+=vec3(.50,.62,.92)*pow(lo,16.)*.16*max(edge,sd);              // light that slides along the round edges
    c+=vec3(.30,.52,1.)*pow(1.-nv,3.)*mix(.20,.46,dark)*(.62+.38*sin(t*1.25)); c*=1.-.45*rib*(.5-.5*sin(vl.y*88.));
    float mid=abs(vl.z), aw=.0045; c=mix(c,vec3(.004,.005,.008),sd*(1.-smoothstep(aw,aw*2.2,mid))*.85*(1.-rib)); c+=vec3(.10,.115,.15)*sd*(1.-smoothstep(0.,aw*1.6,abs(vl.z-aw*2.6)))*(1.-rib)*(.3+key);   // where the two halves meet
    c*=mix(1.,.62,sd*smoothstep(.16,.29,-vl.z)*.6); c+=vec3(.030,.034,.046)*smoothstep(.5,-.6,vl.x)*step(.5,abs(vq.z));
    float seam=abs(vl.x-.41); if(abs(vq.z)>.5&&vl.y<.50&&vl.y>-.76) c=mix(c,vec3(.006),(1.-smoothstep(.004,.013,seam))*.8)+vec3(.10,.13,.20)*(1.-smoothstep(.0,.010,abs(vl.x-.426)))*.35;
    if(abs(vq.z)>.5){ c+=vec3(.04,.30,.85)*exp(-max(d,0.)*14.)*.30*pulse; c*=mix(.60,1.,smoothstep(0.,.025,d)); } }
  else if(vm<1.5){ c=vec3(.70,.74,.80)*(.52+.62*key)*(1.14-.34*abs(vl.x+.16)*2.2)+e*.20*vec3(.96,.98,1.02);
    if(abs(vq.z)>.9){ float h=min(rr(vl.xy,vec2(-.27,1.47),vec2(.10,.09),.02),rr(vl.xy,vec2(.09,1.47),vec2(.10,.09),.02)); c=mix(vec3(.018,.024,.040),c,smoothstep(-.008,.008,h)); c*=mix(1.,.72,(1.-smoothstep(0.,.03,h))*step(0.,h)); }
    if(vq.y>.9){ float o=rr(vl.xz,vec2(-.09,0.),vec2(.375,.125),.03), g=rr(vl.xz,vec2(-.09,-.045),vec2(.33,.045),.012); vec3 in0=mix(vec3(.012,.015,.022),vec3(.035,.20,.62)*(.5+.7*key),1.-smoothstep(-.006,.006,g)); c=mix(c,mix(in0,c,smoothstep(-.007,.007,o)),smoothstep(.04,.22,nv)); }   // open at the end, with the blue tongue in it
    if(abs(vq.x)>.8) c*=.86+.14*smoothstep(0.,.012,abs(abs(vl.z)-.085)); c+=vec3(.9,.95,1.)*pow(max(dot(n,normalize(vec3(-.55,.62,.75)+v)),0.),50.)*.35;
    c*=mix(.45,1.,smoothstep(.88,1.02,vy)); }
  else if(vm<2.5){ n=normalize(n+vb*cos(vl.y*95.)*.5*step(.6,abs(vq.x))); key=max(dot(n,normalize(vec3(-.45,.75,.7))),0.); c=vec3(.060,.067,.085)*(.35+1.3*key)+e*.03; }
  else { float k=clamp((vl.y+1.02)/1.32+vl.x*.25,0.,1.); vec3 a=mix(vec3(.055,.223,.860),vec3(.087,.636,.945),k); float s=1.-smoothstep(0.,.16,abs(k-(1.25-1.5*pulse)));
    c=a*(.94+.10*key)+vec3(.65,.9,1.)*s*step(.001,pulse)*.45+e*.02; if(abs(vq.z)<.5) c=a*.62; }
  c=pow(clamp(c,0.,1.),vec3(.86)); gl_FragColor=vec4(c,1.); }`;
  const pr = g.createProgram()!; for (const [k, s] of [[g.VERTEX_SHADER, VS], [g.FRAGMENT_SHADER, FS]] as [number, string][]) { const o = g.createShader(k)!; g.shaderSource(o, s); g.compileShader(o); if (!g.getShaderParameter(o, g.COMPILE_STATUS)) throw new Error(g.getShaderInfoLog(o) ?? "shader"); g.attachShader(pr, o); }
  g.linkProgram(pr); g.useProgram(pr); const U = (n: string) => g.getUniformLocation(pr, n), u = { R: U("R"), O: U("O"), asp: U("asp"), t: U("t"), dark: U("dark"), pulse: U("pulse"), plug: U("plug") };
  /* build the mesh: every part is an outline pushed out to a thickness, with a round bevel */
  const out: number[] = [], tr = (p: P2) => [(p[0] - 265) / 100, (294 - p[1]) / 100];
  const line = (d: string, n: number) => { const e = document.createElementNS("http://www.w3.org/2000/svg", "path"); e.setAttribute("d", d); const L = e.getTotalLength(), a: P2[] = []; for (let i = 0; i < n; i++) { const p = e.getPointAtLength(i / n * L); a.push([p.x, p.y]); } return a; };
  const rect = (x: number, y: number, w: number, h: number, r: number) => line(`M${x + r} ${y}H${x + w - r}Q${x + w} ${y} ${x + w} ${y + r}V${y + h - r}Q${x + w} ${y + h} ${x + w - r} ${y + h}H${x + r}Q${x} ${y + h} ${x} ${y + h - r}V${y + r}Q${x} ${y} ${x + r} ${y}Z`, 72);
  function part(src: P2[], h: number, b: number, mat: number, sharp = false, bz = b) {
    const P = src.map(tr); const area = P.reduce((s, p, i) => { const q = P[(i + 1) % P.length]; return s + p[0] * q[1] - q[0] * p[1]; }, 0); if (area < 0) P.reverse(); const n = P.length;
    const E = P.map((p, i) => { const q = P[(i + 1) % n], x = q[0] - p[0], y = q[1] - p[1], l = Math.hypot(x, y) || 1; return [y / l, -x / l]; });
    const N = P.map((_, i) => { const a = E[(i + n - 1) % n], c = E[i], x = a[0] + c[0], y = a[1] + c[1], l = Math.hypot(x, y) || 1, k = sharp ? Math.min(2.5, 2 / l) : 1; return [x / l, y / l, k]; });
    const push = (p: P2, z: number, nx: number, ny: number, nz: number) => out.push(p[0], p[1], z, nx, ny, nz, mat), K = 12, ring = (k: number) => { const a = k / K * Math.PI / 2; return { o: b * (1 - Math.cos(a)), z: h - bz + bz * Math.sin(a), c: Math.cos(a) * bz / Math.hypot(Math.cos(a) * bz, Math.sin(a) * b), s: Math.sin(a) * b / Math.hypot(Math.cos(a) * bz, Math.sin(a) * b) }; }, at = (i: number, o: number) => [P[i][0] - N[i][0] * N[i][2] * o, P[i][1] - N[i][1] * N[i][2] * o];
    type Ring = ReturnType<typeof ring>; const quad = (i: number, A: Ring, B: Ring) => { const j = (i + 1) % n, ni = sharp ? E[i] : N[i], nj = sharp ? E[i] : N[j]; const v: [number, Ring, P2][] = [[i, A, ni], [j, A, nj], [j, B, nj], [i, A, ni], [j, B, nj], [i, B, ni]]; for (const [k, q, m] of v) push(at(k, q.o), q.z, m[0] * q.c, m[1] * q.c, q.s); };
    const r: Ring[] = []; for (let k = 0; k <= K; k++) r.push(ring(k)); const lo = r.map(q => ({ ...q, z: -q.z, s: -q.s }));
    for (let i = 0; i < n; i++) { quad(i, lo[0], r[0]); for (let k = 0; k < K; k++) { quad(i, r[k], r[k + 1]); quad(i, lo[k + 1], lo[k]); } }
    const C = P.map((_, i) => at(i, b)), ix = [...C.keys()], cr = (a: P2, c: P2, d: P2) => (c[0] - a[0]) * (d[1] - a[1]) - (c[1] - a[1]) * (d[0] - a[0]); let guard = 9999;
    while (ix.length > 2 && guard--) { let cut = false; for (let i = 0; i < ix.length; i++) { const A = C[ix[(i + ix.length - 1) % ix.length]], D = C[ix[i]], F = C[ix[(i + 1) % ix.length]]; if (cr(A, D, F) < -1e-9) continue; if (ix.some(q => { const p = C[q]; return p !== A && p !== D && p !== F && cr(A, D, p) > 1e-9 && cr(D, F, p) > 1e-9 && cr(F, A, p) > 1e-9; })) continue; for (const p of [A, D, F]) push(p, h, 0, 0, 1); for (const p of [A, F, D]) push(p, -h, 0, 0, -1); ix.splice(i, 1); cut = true; break; } if (!cut) break; }
  }
  part(line("M221 200H291A15 15 0 0 1 306 215V233C306 254 334 250 334 274V340C334 364 306 360 306 381V450A20 20 0 0 1 286 470H226A20 20 0 0 1 206 450V215A15 15 0 0 1 221 200Z", 320), .30, .135, 0, false, .15);
  part(rect(214, 118, 84, 96, 9), .17, .045, 1); part(rect(199, 300, 14, 58, 4), .10, .03, 2);
  const BO = [[237.7, 264.5], [292.8, 264.5], [286.6, 285.3], [260.6, 285.3], [256.4, 301.9], [284.5, 301.9], [232.5, 395.5], [245, 323.8], [223.2, 323.8], [230.4, 294.2]].map(([x, y]) => [258 + (x - 258) * .88, 330 + (y - 330) * .88]);
  part(BO, .310, .008, 3, true); g.uniform2fv(U("B"), new Float32Array(BO.map(tr).flat()));
  const data = new Float32Array(out), cnt = data.length / 7; g.bindBuffer(g.ARRAY_BUFFER, g.createBuffer()); g.bufferData(g.ARRAY_BUFFER, data, g.STATIC_DRAW);
  ([["p", 3, 0], ["n", 3, 12], ["m", 1, 24]] as [string, number, number][]).forEach(([n, s, o]) => { const l = g.getAttribLocation(pr, n); g.enableVertexAttribArray(l); g.vertexAttribPointer(l, s, g.FLOAT, false, 28, o); });
  g.enable(g.DEPTH_TEST); g.clearColor(0, 0, 0, 0);
  let mx = 0, my = 0, ex = 0, ey = 0, sp = 0, sv = 0, on = false, raf = 0, last = 0, T = 0, dead = false; const still = matchMedia("(prefers-reduced-motion:reduce)").matches;
  const pm = (e: PointerEvent) => { const r = cv.getBoundingClientRect(); if (r.width) { mx = Math.max(-1, Math.min(1, (e.clientX - r.left - r.width / 2) / (innerWidth * .45))); my = Math.max(-1, Math.min(1, (e.clientY - r.top - r.height / 2) / (innerHeight * .5))); } }; addEventListener("pointermove", pm);
  const G = g; function draw(t: number) {
    const w = Math.round(cv.offsetWidth * Math.min(2, 1.6 * devicePixelRatio)) || 2, h = Math.round(w * cv.offsetHeight / (cv.offsetWidth || 1)) || 2; if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; }
    const k = still ? 1 : Math.min(1, t / 1.3), en = 1 - Math.pow(1 - k, 4), Y = -.38 + Math.sin(t * .62) * .34 * en + ex * .55 - (1 - en) * 5.6 + sp, X = .13 + Math.sin(t * .47 + 1) * .07 + ey * .35, Z = -.5236 + Math.sin(t * .4) * .03;
    /* the metal plug slips in and out during a spin */
    const pl = Math.pow(Math.cos(sp / 2), 2);
    const cy = Math.cos(Y), sy = Math.sin(Y), cx = Math.cos(X), sx = Math.sin(X), cz = Math.cos(Z), sz = Math.sin(Z), s = .55 + .45 * en;
    /* turn round its own length first, then lean like the logo, then tip towards you */
    const a = [cz * cy, sz * cy, -sy], b = [-sz, cz, 0], c = [cz * sy, sz * sy, cy], q = (v: P2) => [v[0] * s, (v[1] * cx - v[2] * sx) * s, (v[1] * sx + v[2] * cx) * s];
    const ph = still ? 0 : (t + 3) % 5.5, pu = ph < 1.2 ? ph / 1.2 : 0;
    G.viewport(0, 0, w, h); G.clear(G.COLOR_BUFFER_BIT | G.DEPTH_BUFFER_BIT); G.uniformMatrix3fv(u.R, false, [...q(a), ...q(b), ...q(c)]); G.uniform3f(u.O, 0, Math.sin(t * .9) * .05 + (1 - en) * .8, 0); G.uniform1f(u.asp, w / h); G.uniform1f(u.t, t); G.uniform1f(u.plug, pl); G.uniform1f(u.dark, document.documentElement.dataset.theme === "dark" ? 1 : 0); G.uniform1f(u.pulse, pu ? Math.sin(pu * 3.1416) * .5 + pu * .5 : 0); G.drawArrays(G.TRIANGLES, 0, cnt);
  }
  const loop = (now: number) => { if (!on || dead) return; const d = Math.min(.05, (now - last) / 1000 || 0); last = now; if (cv.isConnected && cv.offsetWidth) { T += d; ex += (mx - ex) * Math.min(1, d * 5); ey += (my - ey) * Math.min(1, d * 5); if (sv > 0) { const st = Math.min(sv, d * (1.5 + sv * 2.2)); sp += st; sv -= st; if (sv <= .001) { sv = 0; sp = 0; } } draw(T); } raf = requestAnimationFrame(loop); };
  return { spin() { if (!sv) sv = Math.PI * 2; }, play() { if (still) { draw(3); return; } if (!on) { on = true; last = performance.now(); raf = requestAnimationFrame(loop); } }, stop() { on = false; cancelAnimationFrame(raf); }, dispose() { dead = true; on = false; cancelAnimationFrame(raf); removeEventListener("pointermove", pm); setTimeout(() => { if (!cv.isConnected) g.getExtension("WEBGL_lose_context")?.loseContext(); }, 0); } };
}
