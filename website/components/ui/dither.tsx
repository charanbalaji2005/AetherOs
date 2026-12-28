"use client";
import { useEffect, useRef } from "react";
import { cn } from "@/lib/utils";

const VERT = "attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}";
const FRAG = `precision highp float;
uniform sampler2D img;uniform vec2 res,isz,ptr;uniform float cell,lens,focus;
float b2(vec2 a){a=floor(a);return fract(a.x/2.+a.y*a.y*.75);}
float b8(vec2 a){return b2(.25*a)*.0625+b2(.5*a)*.25+b2(a);}
vec2 cover(vec2 px){float s=max(res.x/isz.x,res.y/isz.y);vec2 o=(res-isz*s)*vec2(.5,focus);return (px-o)/(isz*s);}
void main(){
  vec2 px=vec2(gl_FragCoord.x,res.y-gl_FragCoord.y);
  vec3 real=texture2D(img,cover(px)).rgb;
  vec2 c=(floor(px/cell)+.5)*cell;float l=texture2D(img,cover(c)).r;
  float on=step(b8(px/cell)*.92+.04,pow(l,1.12)*1.12);
  float d=distance(px,ptr);float k=smoothstep(lens,lens*.62,d);
  gl_FragColor=vec4(mix(vec3(mix(.035,.965,on)),real,k),1.);
}`;

/** A picture drawn with an 8×8 Bayer dither in WebGL. The pointer clears a lens that shows the real picture. */
export function Dither({ src, alt = "", className, focus = 0.4 }: { src: string; alt?: string; className?: string; focus?: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const cv = ref.current!, gl = cv.getContext("webgl", { antialias: false, preserveDrawingBuffer: true });
    if (!gl) return;
    const prog = gl.createProgram()!;
    for (const [t, s] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, FRAG]] as const) { const sh = gl.createShader(t)!; gl.shaderSource(sh, s); gl.compileShader(sh); gl.attachShader(prog, sh); }
    gl.bindAttribLocation(prog, 0, "p"); gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return;
    gl.useProgram(prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    const u = (n: string) => gl.getUniformLocation(prog, n);
    const img = new Image(); let ready = false, raf = 0, x = -9999, y = -9999, tx = x, ty = y, r = 0, tr = 0;
    const draw = () => {
      raf = 0; if (!ready) return;
      const dpr = Math.min(devicePixelRatio || 1, 2);
      x += (tx - x) * 0.18; y += (ty - y) * 0.18; r += (tr - r) * 0.12;
      gl.viewport(0, 0, cv.width, cv.height);
      gl.uniform2f(u("res"), cv.width, cv.height); gl.uniform2f(u("isz"), img.width, img.height); gl.uniform2f(u("ptr"), x * dpr, y * dpr);
      gl.uniform1f(u("cell"), Math.max(2, Math.round(2.4 * dpr))); gl.uniform1f(u("lens"), Math.max(r * dpr, 0.01)); gl.uniform1f(u("focus"), focus);
      gl.drawArrays(gl.TRIANGLES, 0, 3); cv.style.opacity = "1";
      if (Math.abs(tr - r) > 0.5 || Math.abs(tx - x) > 0.3 || Math.abs(ty - y) > 0.3) raf = requestAnimationFrame(draw);
    };
    const ask = () => { raf ||= requestAnimationFrame(draw); };
    const ro = new ResizeObserver(() => { const d = Math.min(devicePixelRatio || 1, 2); cv.width = Math.max(1, cv.clientWidth * d); cv.height = Math.max(1, cv.clientHeight * d); ask(); });
    const move = (e: PointerEvent) => { const b = cv.getBoundingClientRect(); tx = e.clientX - b.left; ty = e.clientY - b.top; if (tr === 0) { x = tx; y = ty; } tr = 170; ask(); };
    const leave = () => { tr = 0; ask(); };
    img.onload = () => {
      gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
      try { gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, img); } catch { return; } // the plain picture below stays visible
      for (const [k, v] of [[gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE], [gl.TEXTURE_MIN_FILTER, gl.LINEAR]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
      ready = true; ask();
    };
    img.src = src; ro.observe(cv);
    const host = cv.parentElement!; host.addEventListener("pointermove", move); host.addEventListener("pointerleave", leave);
    return () => { ro.disconnect(); cancelAnimationFrame(raf); host.removeEventListener("pointermove", move); host.removeEventListener("pointerleave", leave); };
  }, [src, focus]);
  return (
    <div className={cn("relative overflow-hidden bg-black", className)}>
      <img src={src} alt={alt} className="absolute inset-0 size-full object-cover" style={{ objectPosition: `50% ${focus * 100}%` }} />
      <canvas ref={ref} aria-hidden className="absolute inset-0 size-full opacity-0" />
    </div>
  );
}
