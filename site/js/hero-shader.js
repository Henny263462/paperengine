// Hero background: a refractive liquid-glass sheet over soft light, WebGL2.
// Falls back to the CSS gradient on .hero when WebGL2 is missing or fails.
(function () {
  "use strict";

  var canvas = document.getElementById("hero-canvas");
  if (!canvas) return;
  var gl = canvas.getContext("webgl2", {
    alpha: false, antialias: false, depth: false, stencil: false,
    premultipliedAlpha: false, powerPreference: "low-power",
  });
  if (!gl) return;

  var VERT = "#version 300 es\n" +
    "in vec2 a;void main(){gl_Position=vec4(a,0.,1.);}";

  var FRAG = [
    "#version 300 es",
    "precision highp float;",
    "uniform vec2 uRes;uniform float uTime;uniform vec2 uPtr;",
    "out vec4 o;",
    // Height field: domain-warped sine layers give slow, liquid sheets.
    "float height(vec2 p,float t){",
    "  vec2 q=p;float v=0.,a=1.;",
    "  for(int i=0;i<4;i++){float f=float(i);",
    "    q+=.42*vec2(sin(q.y*1.15+t*.23+f*1.9),sin(q.x*1.05-t*.19+f*2.7));",
    "    v+=a*sin(dot(q,vec2(.8,.6))+f*1.3+t*.1);",
    "    q=mat2(.8,-.6,.6,.8)*q*1.33;a*=.55;}",
    "  return v;}",
    // What the glass refracts: a dark room, a warm and a cool light, fine beams.
    "vec3 scene(vec2 p,float t){",
    "  vec2 w=p-vec2(.58+.05*sin(t*.11),.12+.04*cos(t*.13));",
    "  vec2 b=p-vec2(-.62,.38+.05*sin(t*.09));",
    "  float warm=exp(-dot(w,w)*3.),cool=exp(-dot(b,b)*2.6);",
    "  vec3 c=vec3(.012,.014,.02);",
    "  c+=vec3(1.,.36,.72)*warm*.5+vec3(.2,.36,.75)*cool*.38;",
    "  float u=p.x*.82-p.y*.57;",
    "  float beams=pow(.5+.5*sin(u*21.+t*.12),60.)+.7*pow(.5+.5*sin(u*9.3-1.7),40.);",
    "  c+=(vec3(1.,.74,.9)*warm+vec3(.6,.75,1.)*cool+.04)*beams*1.1;",
    "  return c;}",
    "void main(){",
    "  float t=uTime;",
    "  vec2 p=(gl_FragCoord.xy-.5*uRes)/uRes.y;",
    "  vec2 ptr=(uPtr-.5)*vec2(uRes.x/uRes.y,1.);",
    "  vec2 hp=p*3.4+ptr*.15;",
    "  float e=.01;",
    "  float h0=height(hp,t);",
    "  vec2 g=vec2(height(hp+vec2(e,0.),t)-h0,height(hp+vec2(0.,e),t)-h0)/e;",
    "  vec3 n=normalize(vec3(-g*.36,1.));",
    // Per-channel refraction gives the dispersion at steep slopes.
    "  vec2 d=n.xy;",
    "  vec3 col=vec3(scene(p+d*.2,t).r,scene(p+d*.214,t).g,scene(p+d*.23,t).b);",
    "  vec3 L=normalize(vec3(.35+ptr.x*.5,.6+ptr.y*.5,1.));",
    "  vec3 H=normalize(L+vec3(0.,0.,1.));",
    "  float spec=pow(max(dot(n,H),0.),520.);",
    "  float fres=pow(1.-n.z,2.);",
    "  float lit=.35+.65*exp(-dot(p-vec2(.4,.1),p-vec2(.4,.1))*.9);",
    "  col*=.6+.4*pow(n.z,6.);",
    "  col+=vec3(1.,.93,.85)*spec*.45*lit;",
    "  col+=mix(vec3(.3,.45,.85),vec3(1.,.55,.82),smoothstep(-.7,.7,p.x))*fres*.45*lit;",
    "  col=1.-exp(-col*1.25);",
    "  vec2 v=gl_FragCoord.xy/uRes-.5;",
    "  col*=1.-dot(v,v)*.7;",
    "  col+=(fract(sin(dot(gl_FragCoord.xy,vec2(12.9898,78.233)))*43758.5453)-.5)/255.;",
    "  o=vec4(col,1.);",
    "}",
  ].join("\n");

  function compile(type, src) {
    var s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
      console.warn("[PaperEngine] shader:", gl.getShaderInfoLog(s));
      return null;
    }
    return s;
  }

  var vs = compile(gl.VERTEX_SHADER, VERT);
  var fs = compile(gl.FRAGMENT_SHADER, FRAG);
  if (!vs || !fs) return;
  var prog = gl.createProgram();
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.bindAttribLocation(prog, 0, "a");
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return;
  gl.useProgram(prog);

  var buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);

  var uRes = gl.getUniformLocation(prog, "uRes");
  var uTime = gl.getUniformLocation(prog, "uTime");
  var uPtr = gl.getUniformLocation(prog, "uPtr");

  var reduce = window.matchMedia("(prefers-reduced-motion: reduce)");
  var MAX_DPR = 1.5;
  // Below native resolution on dense screens; the field is smooth enough.
  var scale = (window.devicePixelRatio || 1) > 1 ? 0.75 : 1;
  var time = 14.0;
  var last = 0;
  var raf = 0;
  var onScreen = true;
  var ptr = { x: 0.5, y: 0.5, tx: 0.5, ty: 0.5 };
  var slow = 0;
  var frames = 0;

  function resize() {
    var dpr = Math.min(window.devicePixelRatio || 1, MAX_DPR) * scale;
    var w = Math.max(1, Math.round(canvas.clientWidth * dpr));
    var h = Math.max(1, Math.round(canvas.clientHeight * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    gl.viewport(0, 0, w, h);
  }

  function render() {
    resize();
    gl.uniform2f(uRes, canvas.width, canvas.height);
    gl.uniform1f(uTime, time);
    gl.uniform2f(uPtr, ptr.x, ptr.y);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  function frame(now) {
    raf = 0;
    var dt = last ? Math.min((now - last) / 1000, 0.05) : 0;
    last = now;
    time += dt;
    ptr.x += (ptr.tx - ptr.x) * 0.04;
    ptr.y += (ptr.ty - ptr.y) * 0.04;
    render();
    // Drop resolution once if the GPU struggles.
    if (scale > 0.6 && dt > 0) {
      frames++;
      if (dt > 0.024) slow++;
      if (frames === 90) {
        if (slow > 45) scale *= 0.66;
        frames = 0;
        slow = 0;
      }
    }
    schedule();
  }

  function running() {
    return !reduce.matches && onScreen && !document.hidden;
  }

  function schedule() {
    if (!raf && running()) raf = requestAnimationFrame(frame);
  }

  function halt() {
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
    last = 0;
  }

  function refresh() {
    if (running()) schedule();
    else {
      halt();
      render();
    }
  }

  window.addEventListener("pointermove", function (e) {
    ptr.tx = e.clientX / window.innerWidth;
    ptr.ty = 1 - e.clientY / window.innerHeight;
  }, { passive: true });
  window.addEventListener("resize", function () { if (!raf) render(); });
  document.addEventListener("visibilitychange", refresh);
  if (reduce.addEventListener) reduce.addEventListener("change", refresh);
  if ("IntersectionObserver" in window) {
    new IntersectionObserver(function (entries) {
      onScreen = entries[0].isIntersecting;
      refresh();
    }).observe(canvas);
  }
  canvas.addEventListener("webglcontextlost", function (e) {
    e.preventDefault();
    halt();
    canvas.classList.remove("is-ready");
  });

  render();
  canvas.classList.add("is-ready");
  schedule();
})();
