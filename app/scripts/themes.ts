export const THEME_BOOT_SCRIPT = `(function(){try{var t=localStorage.getItem("theme");if(t!=="light"&&t!=="dark"){t=matchMedia("(prefers-color-scheme: dark)").matches?"dark":"light"}var r=document.documentElement;r.dataset.theme=t;r.style.colorScheme=t;var m=document.querySelector('meta[name="theme-color"]');if(m)m.setAttribute("content",t==="dark"?"#10141b":"#f4efe6")}catch(e){}})();`;

export type Theme = "light" | "dark";

// <button class="theme" reveal="tiles"> or reveal="wave"; without the attribute it is the wave
export type Reveal = "tiles" | "wave";

const STORAGE_KEY = "theme";

// Wave: the new theme spreads from the pressed button like a drop in water. Every edge is a circle around the button with
// a swell running along it, and they follow each other at a fixed distance (EDGES):
//   two fine ripples   the old theme is still seen between them
//   the crest          a broad band
//   behind it          the new theme
// Ripples and crest are gaps in the old page through which the primary colour of the new theme shows. All edges are
// closed curves in two clip-paths with the same number of points in every keyframe, so the browser only moves a few
// hundred points per frame and the edges stay sharp at any pixel ratio.
const WAVE_MS = 1000;
const STEPS = 30; // keyframes; the browser interpolates between them
const POINTS = 56; // points of one edge
const EDGES = [0, 0.005, 0.034, 0.045, 0.082] as const; // delay of each edge, as a share of the animation
const BACK = 0.15; // delay of the last edge, the one the new theme starts at
const SWELL = 0.04; // height of the swell, as a share of the radius
const CALM = 260; // px; a smaller circle swells less, so the drop starts out round

// Tiles: a tide of tiles from 2 to 16 px, drawn by the graphics card. From the outside to the origin:
//   spray    streamers of dust and fine contour lines in the colours of the OLD theme; the old page crumbles
//   front    a mosaic of plain, split, dotted and framed tiles in which the old colours turn into the new ones
//   wake     flecks of the NEW colours that lie on the new page and get fewer
// Primary and secondary colour share the tide: in patches, or one in front and the other behind.
//
// No run is like another: rollTide() throws the dice for the place it comes from (any side, a corner, the middle of the
// page, near or far away), for its rhythm, for the kind of water (bays, tongues, rolling swell, crystals, and mixtures
// of them), for current, spray and contour lines, for the sizes and shapes of the tiles and for the accents.
//
// The old page is cut along the very same line: frontAt() is the function front() of the shader in TypeScript, with the same
// random numbers. So both pages reach right up to the tiles and there is no gap between them. The closed front hides the
// cut. Without WebGL 2 the wave is played instead.
const SMALL = 768; // px; a narrower screen is a phone: tiles, front and spray are about half as large there
const UNIT = 4; // px; tiles are a part of it, the same, 2 and 4 times as large
const UNIT_SMALL = 2;
const CORE = 20; // px; half of the closed front
const CORE_SMALL = 11;
const STEP = 8; // px; the cut follows the front in steps of this size, they stay under the front
const STEP_SMALL = 4;
const SLOW_MS = 28; // when most pictures took longer than this, the next run is drawn with half the resolution
const ACCENTS = ["icon-teal", "icon-blue", "icon-purple", "icon-pink", "icon-yellow", "icon-orange", "icon-red"];

const SAFETY_MS = 7000; // a transition that is still running after this is skipped, never cut off mid-way

let switching = false;
let token = 0;
let styleEl: HTMLStyleElement | null = null;
let liveAnims: Animation[] = [];

const clipStyle = (): HTMLStyleElement => {
  if (styleEl?.isConnected) return styleEl;
  styleEl = document.createElement("style");
  styleEl.dataset.themeRaster = "";
  document.head.append(styleEl);
  return styleEl;
};

const PROBE = "theme-origin"; // see markOrigin
const MOSAIC = "theme-mosaic"; // the canvas of the tiles

// While a switch runs the page must not fade its own colours (the reveal would show a half-faded theme), and the
// two snapshots are stacked normally: the browser default adds them, which brightens every partly covered pixel.
const BASE_RULE =
  ":root[data-vt] *,:root[data-vt] *::before,:root[data-vt] *::after{transition:none!important}" +
  ":root[data-vt]::view-transition-old(root),:root[data-vt]::view-transition-new(root){animation:none!important;mix-blend-mode:normal!important}" +
  // the old page on top, the crest behind both
  ":root[data-vt]::view-transition-image-pair(root){background:var(--primary)}" +
  ":root[data-vt]::view-transition-old(root){z-index:1}" +
  // the mosaic lies above both pages and is not animated itself
  `:root[data-vt]::view-transition-group(${MOSAIC}),:root[data-vt]::view-transition-new(${MOSAIC}){animation:none!important}` +
  `:root[data-vt]::view-transition-group(${PROBE}){animation:none!important;visibility:hidden}`;

export const storedTheme = (): Theme | null => {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    return value === "light" || value === "dark" ? value : null;
  } catch {
    return null;
  }
};

export const storeTheme = (theme: Theme): void => {
  try {
    localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    // private mode: the switch still works for this page
  }
};

export const currentTheme = (): Theme => {
  const value = document.documentElement.dataset.theme;
  if (value === "dark" || value === "light") return value;
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
};

const paintThemeMeta = (theme: Theme): void => {
  document
    .querySelector('meta[name="theme-color"]')
    ?.setAttribute("content", theme === "dark" ? "#10141b" : "#f4efe6");
  for (const button of document.querySelectorAll<HTMLButtonElement>("button.theme")) {
    button.setAttribute("aria-pressed", String(theme === "dark"));
    button.setAttribute(
      "aria-label",
      theme === "dark" ? "Switch to light theme" : "Switch to dark theme",
    );
  }
};

export const applyTheme = (theme: Theme): void => {
  const root = document.documentElement;
  root.dataset.theme = theme;
  root.style.colorScheme = theme;
  paintThemeMeta(theme);
};

const release = (generation: number): void => {
  if (generation !== token) return;
  token += 1;
  switching = false;
  for (const animation of liveAnims) animation.cancel();
  liveAnims = [];
  probe?.remove();
  mosaic?.canvas.remove();
  probe = null;
  if (styleEl) styleEl.textContent = "";
  delete document.documentElement.dataset.vt;
};

let pressedButton: Element | null = null;
let armed = false;

const readReveal = (): Reveal => {
  const button = pressedButton ?? document.querySelector("button.theme");
  return button?.getAttribute("reveal") === "tiles" ? "tiles" : "wave";
};

const canTransition = (): boolean =>
  typeof document.startViewTransition === "function" &&
  !window.matchMedia("(prefers-reduced-motion: reduce)").matches;

// The swell at an angle and its slope: three runs of different length that travel against each other.
const swell = (angle: number, time: number, phase: number): [number, number] => {
  let height = 0;
  let slope = 0;
  for (const [count, share, speed] of [
    [5, 0.55, 3],
    [8, 0.33, -4],
    [13, 0.12, 6],
  ] as const) {
    const at = count * (angle + phase) + speed * time;
    height += share * Math.sin(at);
    slope += share * count * Math.cos(at);
  }
  return [height, slope];
};

const swellHeight = (radius: number): number => radius * SWELL * Math.min(1, radius / CALM);

// One edge as a closed curve. Every point knows its tangent, so a few points are enough for a smooth line.
const outline = (x: number, y: number, radius: number, time: number, phase: number): string => {
  const step = (2 * Math.PI) / POINTS;
  const high = swellHeight(radius);
  const at = (index: number): [number, number, number, number] => {
    const angle = index * step;
    const [height, slope] = swell(angle, time, phase);
    const r = radius + high * height;
    const dr = high * slope;
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    return [x + r * cos, y + r * sin, ((dr * cos - r * sin) * step) / 3, ((dr * sin + r * cos) * step) / 3];
  };
  const n = (value: number): string => value.toFixed(1);
  let from = at(0);
  let d = `M${n(from[0])} ${n(from[1])}`;
  for (let index = 1; index <= POINTS; index++) {
    const to = at(index % POINTS);
    d += `C${n(from[0] + from[2])} ${n(from[1] + from[3])} ${n(to[0] - to[2])} ${n(to[1] - to[3])} ${n(to[0])} ${n(to[1])}`;
    from = to;
  }
  return `${d}Z`;
};

// quick out of the button, steady across the page
const run = (time: number): number => {
  const t = Math.min(1, Math.max(0, time));
  return 0.45 * t + 0.55 * t * t * (3 - 2 * t);
};

const onOld = "::view-transition-old(root)";
const onNew = "::view-transition-new(root)";

type Stage = { x: number; y: number; width: number; height: number };

let probe: HTMLElement | null = null;

// The browser draws the two pages on a stage that can be larger than the window: Chrome on a phone adds the area under
// the address bar. A point that is marked on the button shows where the button is on that stage.
const markOrigin = (): void => {
  const box = (pressedButton ?? document.querySelector("button.theme"))?.getBoundingClientRect();
  probe = document.createElement("i");
  probe.style.cssText =
    `position:fixed;width:1px;height:1px;opacity:0;pointer-events:none;view-transition-name:${PROBE};` +
    `left:${box?.width ? box.left + box.width / 2 : window.innerWidth / 2}px;top:${box?.width ? box.top + box.height / 2 : 0}px`;
  document.body.append(probe);
};

const readStage = (): Stage => {
  const root = document.documentElement;
  const page = getComputedStyle(root, "::view-transition-group(root)");
  const width = Math.max(parseFloat(page.width) || 0, window.innerWidth, root.clientWidth);
  const height = Math.max(parseFloat(page.height) || 0, window.innerHeight, root.clientHeight);
  const mark = getComputedStyle(root, `::view-transition-group(${PROBE})`).transform;
  if (mark && mark !== "none") {
    const { m41, m42 } = new DOMMatrixReadOnly(mark);
    return { x: m41, y: m42, width, height };
  }
  const box = probe?.getBoundingClientRect();
  return { x: box?.left ?? width / 2, y: box?.top ?? 0, width, height };
};

const VERTEX = `#version 300 es
void main(){vec2 p=vec2(gl_VertexID&1,gl_VertexID>>1)*4.-1.;gl_Position=vec4(p,0,1);}`;

const FRAGMENT = `#version 300 es
precision highp float;precision highp int;
uniform sampler2D grain;uniform vec2 size,origin;
uniform float dots,radius,tide,time,seed,unit,core,spray,shore;
uniform float bay,ripple,twist,warp,bays,waves,tongues,swell,crystal,swellX,swellY;
uniform float rays,reachOut,curl,herding,large,middle,dust,bricks,brickWay,order,sparks,round_,lines,vein,contrast,duet,patchy,depthy,crest,linesTwo;
uniform vec3 oldMain,newMain,oldTwo,newTwo,oldSpark,newSpark,oldGlint,newGlint,oldBack,newBack;
out vec4 color;

// All randomness comes from one small texture of random numbers: four of them for a tile, or smooth noise between them.
vec4 pick(vec2 id,int salt){return texelFetch(grain,(ivec2(id)+salt*ivec2(37,91))&255,0);}
float noise(vec2 v){vec2 i=floor(v),f=v-i;return texture(grain,(i+f*f*(3.-2.*f)+.5)/256.).r;}
mat2 turned(float a){float c=cos(a),s=sin(a);return mat2(c,s,-s,c);}
float zigzag(float v){return abs(fract(v)*2.-1.)*2.-1.;}
// How far a place is ahead of the front. Five kinds of water are added up; all of them are bent by a slow current first.
float front(vec2 d){
  float far=length(d);
  vec2 v=turned(twist*far/900.+time*twist*.5)*d;
  v+=warp*(vec2(noise(v/170.+seed),noise(v/170.+seed+41.))-.5);
  vec2 w=vec2(.8*v.x-.6*v.y,.6*v.x+.8*v.y);
  float slow=noise(v/bay+vec2(seed,time*1.3))*2.-1.;
  float sum=slow*bays;
  sum+=(noise(w/ripple+vec2(time*2.4,seed-time*1.5))*2.-1.)*waves;
  sum+=(1.-abs(noise(w/(bay*.62)+vec2(seed+17.,-time*1.1))*2.-1.)*3.)*tongues;
  sum+=sin(v.x*swellX+v.y*swellY+time*3.5+slow*1.6+seed)*swell;
  sum+=(zigzag((w.x+w.y*.35)/(bay*.9)+seed-time*.5)+zigzag((w.y-w.x*.5)/(bay*.57)+time*.4))*crystal;
  return far-radius-tide*clamp(sum,-1.,1.);
}
// square, diamond, disc or cross; q is the distance from the middle, h half the size, cut what is taken off all round
bool inside(vec2 q,vec2 h,float cut,float kind,float line){
  vec2 r=h-cut;
  if(r.x<=0.||r.y<=0.)return false;
  if(kind<.5)return q.x<r.x&&q.y<r.y;
  if(kind<1.5)return q.x+q.y<r.x*1.2;
  if(kind<2.5)return dot(q,q)<r.x*r.x*1.1;
  return min(q.x,q.y)<line&&max(q.x,q.y)<r.x;
}
void main(){
  vec2 p=vec2(gl_FragCoord.x,size.y-gl_FragCoord.y);
  color=vec4(0);
  float here=length(p/dots-origin);
  if(here>radius+tide+core+spray*2.4+24.||here<radius-tide-core-shore*2.1-24.)return;

  // which tile: a block of 4 x 4 units is one tile, or four, each of those can be four again, and some of them dust; two
  // that lie side by side can be a brick
  float tile=unit*4.;vec2 block=floor(p/tile);
  float herd=noise(block/6.+seed);herd*=herd*herding;
  vec2 cell=vec2(tile);
  if(pick(block,1).x>large+herd*.7){
    tile=unit*2.;vec2 own=floor(p/tile);cell=vec2(tile);
    vec4 fate=pick(own,2);
    if(fate.y<bricks){tile=unit;cell=fate.z<brickWay?vec2(unit*2.,unit):vec2(unit,unit*2.);}
    else if(fate.x>middle+herd*.7){
      tile=unit;
      float parts=mod(unit,2.)<.5?2.:mod(unit,3.)<.5?3.:1.;
      if(parts>1.&&pick(floor(p/tile),3).x<dust)tile=unit/parts;
      cell=vec2(tile);
    }
  }
  vec2 id=floor(p/cell),s=p-(id+.5)*cell,q=abs(s),h=cell*.5,d=(id+.5)*cell/dots-origin;
  vec4 luck=pick(id,int(cell.x+cell.y*3.)+4);float a=luck.x,b=luck.y,c=luck.z,g=luck.w;
  // in some patches the tiles come in a woven order instead of by chance
  if(noise(d/75.+seed*3.)<order)b=fract(52.9829189*fract(dot(id,vec2(.06711056,.00583715))));
  // the distance to the front in px: its value divided by how steep it is
  float far=length(d),f0=front(d);
  float e=f0/max(.5,length(vec2(front(d+vec2(5,0)),front(d+vec2(0,5)))-f0)/5.)+(a-.5)*8.;
  float half_=min(h.x,h.y),line=max(1.,floor(dots*.8));
  bool square=cell.x==cell.y,big=max(cell.x,cell.y)>unit;
  // streamers: noise that is drawn out along the way, runs outwards and drifts off with the current
  vec2 way=turned(curl*(noise(d/210.+seed*3.)-.5+(noise(d/90.+seed*5.)-.5)*.5))*(d/max(far,1.));
  float stream=noise(way*rays+vec2(seed+far/230.-time*4.,seed))*.72+noise(way*rays*2.3+vec2(seed,far/120.-time*4.5))*.28;
  float shape=big&&square&&g<round_?1.+floor(fract(g*53.)*3.):0.;
  bool glint=fract(c*31.)<sparks;bool second=fract(c*97.)<.4;
  float veins=smoothstep(.56,.74,noise(d/120.+vec2(seed*4.,time)))*vein; // the accent also runs through the tiles in veins
  // primary or secondary: tile by tile, so where they meet they are scattered into each other
  float mixTwo=duet+(noise(d/(bay*.6)+vec2(seed*6.,time*.6))-.5)*2.*patchy+clamp(e/spray,-1.,1.)*depthy;
  float two=step(fract(c*61.),smoothstep(.15,.85,mixTwo));
  vec3 oldBase=mix(oldMain,oldTwo,two),newBase=mix(newMain,newTwo,two);
  vec3 oldTone=mix(oldBase,second?oldGlint:oldSpark,glint?1.:veins)*(1.+(a-.5)*contrast);
  vec3 newTone=mix(newBase,second?newGlint:newSpark,glint?1.:veins)*(1.+(a-.5)*contrast);

  if(e>core){
    float k=1.-(e-core)/(spray*(.3+reachOut*stream));
    if(k>0.){
      float dense=k*k*(.22+stream)+smoothstep(.72,1.,k)*.9;
      float there=smoothstep(0.,.1,dense-b); // a tile comes up softly, its edges are sharp all the time
      if(b<dense){
        float cut=half_-max(floor(half_*mix(.4,1.,min(1.,k*1.3))+.5),.5);
        bool frame=big&&fract(a*17.)<.36;
        if(inside(q,h,cut,shape,line)&&!(frame&&inside(q,h,cut+line,shape,line)))
          color=vec4(oldTone,1)*there*(.55+.45*min(1.,k*2.2));
        else if(big&&k>.6)color=vec4(oldBack,1)*there;
      }
    }
    if(color.a<.5){
      // contour lines, broken where the stream is thin; a unit belongs to a line when the line runs between it and the next
      float w=unit/dots,h=pick(floor(p/unit),9).x;vec2 u=(floor(p/unit)+.5)*w-origin;
      vec3 f=(vec3(front(u),front(u+vec2(w,0)),front(u+vec2(0,w)))-core)/(spray*.42)-.9;
      vec3 n=floor(f);float ring=max(n.x,max(n.y,n.z));
      if(ring>=0.&&ring<lines&&(n.x!=n.y||n.x!=n.z)&&h<(.35+stream)*(1.-ring/(lines+.6)))
        color=vec4(mix(oldMain,oldTwo,linesTwo),1)*(1.-ring*.16);
    }
    return;
  }
  if(e>-core){
    float turn=smoothstep(-core,core,e+(stream-.5)*24.);
    bool old=c<turn;
    vec3 tint=old?oldTone:newTone;
    vec3 other=old?newBase:oldBase;
    if(big){ // what is inlaid
      float kind=fract(b*7.);
      if(kind<.16){if(s.x+s.y>0.)tint*=.8;}
      else if(kind<.3){if(s.x-s.y>0.)tint=mix(tint,other,.5);}
      else if(kind<.42){if(inside(q,h,half_*.64,0.,line))tint=other;}
      else if(kind<.54){if(inside(q,h,half_*.38,0.,line)&&!inside(q,h,half_*.38+line,0.,line))tint*=.72;}
      else if(kind<.62){if(square&&inside(q,h,half_*.3,1.,line))tint=mix(tint,vec3(1),.16);}
      // light from the top left
      if(s.x<-h.x+line||s.y<-h.y+line)tint*=1.12;
      if(s.x>h.x-line||s.y>h.y-line)tint*=.78;
    }
    tint=mix(tint,mix(max(oldMain,newMain),max(oldTwo,newTwo),crest)*1.12,.45*exp(-e*e/40.)); // the crest catches the light
    color=vec4(min(tint,1.),1);
    return;
  }
  // the wake lies directly on the new page
  float wake=1.-(-e-core)/(shore*(.3+reachOut*stream));
  float dense=wake*wake*(.2+stream)+smoothstep(.72,1.,wake)*.9;
  if(wake<=0.||b>=dense)return;
  float there=smoothstep(0.,.1,dense-b);
  float cut=half_-max(floor(half_*mix(.3,1.,sqrt(wake))+.5),.5);
  bool frame=big&&fract(a*17.)<.5;
  if(inside(q,h,cut,shape,line)&&!(frame&&inside(q,h,cut+line,shape,line)))color=vec4(newTone,1)*there;
}`;

const grain = Uint8Array.from({ length: 256 * 256 * 4 }, () => Math.random() * 256);

type Mosaic = { canvas: HTMLCanvasElement; gl: WebGL2RenderingContext; at: (name: string) => WebGLUniformLocation | null };
let mosaic: Mosaic | null | undefined; // undefined: not tried yet, null: not possible here

let pending: { canvas: HTMLCanvasElement; gl: WebGL2RenderingContext; program: WebGLProgram } | null = null;

// Hands the shader to the driver and does not wait for it, so this may run while the pointer is moving.
const startMosaic = (): void => {
  if (pending || (mosaic !== undefined && !mosaic?.gl.isContextLost())) return;
  const canvas = document.createElement("canvas");
  const wish: WebGLContextAttributes = { alpha: true, antialias: false, depth: false, powerPreference: "high-performance" };
  let gl = canvas.getContext("webgl2", { ...wish, failIfMajorPerformanceCaveat: true });
  if (!gl) {
    coarse = true; // the browser has no graphics card at hand and calculates every pixel itself
    gl = canvas.getContext("webgl2", wish);
  }
  if (!gl) {
    mosaic = null;
    return;
  }
  const program = gl.createProgram();
  for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
    const shader = gl.createShader(type);
    if (!shader) continue;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  pending = { canvas, gl, program };

  // as soon as the driver is done, one picture nobody sees: the first real one then costs nothing extra
  const parallel = gl.getExtension("KHR_parallel_shader_compile") as { COMPLETION_STATUS_KHR: number } | null;
  const look = (): void => {
    if (pending?.program !== program) return;
    if (parallel && !gl.getProgramParameter(program, parallel.COMPLETION_STATUS_KHR)) {
      window.setTimeout(look, 30);
      return;
    }
    if (!readyMosaic()) return;
    if (mosaic) sizeMosaic(mosaic, finest());
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.flush();
  };
  window.setTimeout(look, 30);
};

const readyMosaic = (): Mosaic | null => {
  startMosaic();
  if (!pending) return mosaic ?? null;
  const { canvas, gl, program } = pending;
  pending = null;
  mosaic = null;
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  gl.useProgram(program);
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, 256, 256, 0, gl.RGBA, gl.UNSIGNED_BYTE, grain);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); // no smaller versions of the texture
  canvas.setAttribute("aria-hidden", "true");
  canvas.style.cssText =
    `position:fixed;left:0;top:0;pointer-events:none;z-index:2147483647;image-rendering:pixelated;view-transition-name:${MOSAIC}`;
  mosaic = { canvas, gl, at: (name) => gl.getUniformLocation(program, name) };
  return mosaic;
};

// #rrggbb or anything else the browser knows, as three numbers from 0 to 1
let pen: CanvasRenderingContext2D | null = null;
const readColor = (name: string): [number, number, number] => {
  pen ??= document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  if (!pen) return [0.5, 0.5, 0.5];
  pen.fillStyle = getComputedStyle(document.documentElement).getPropertyValue(name).trim() || "#888";
  pen.fillRect(0, 0, 1, 1);
  const [red = 0, green = 0, blue = 0] = pen.getImageData(0, 0, 1, 1).data;
  return [red / 255, green / 255, blue / 255];
};

type Color = [number, number, number];
type Palette = { main: Color; two: Color; spark: Color; glint: Color; back: Color };
const readPalette = (accents: readonly string[]): Palette => ({
  main: readColor("--primary"),
  two: readColor("--secondary"),
  spark: readColor(`--${accents[0]}`),
  glint: readColor(`--${accents[1]}`),
  back: readColor("--background-0"),
});

const between = (low: number, high: number): number => low + Math.random() * (high - low);

// Two accents of the theme that were not used last time.
const rollAccents = (): string[] => {
  const pool = ACCENTS.filter((name) => !lastAccents.includes(name)).sort(() => Math.random() - 0.5);
  lastAccents = pool.slice(0, 2);
  return lastAccents;
};
let lastAccents: string[] = [];

// Where the tide comes from, in px inside the window. The angle always differs clearly from the last one, also after a
// new page was loaded.
const rollOrigin = (width: number, height: number): [number, number] => {
  let last = Math.random() * 360;
  try {
    last = Number(sessionStorage.getItem("tide") ?? last);
  } catch {
    // private mode: then only chance decides
  }
  const angle = (last + between(75, 285)) % 360;
  try {
    sessionStorage.setItem("tide", angle.toFixed(0));
  } catch {
    // see above
  }
  const x = Math.cos((angle * Math.PI) / 180);
  const y = Math.sin((angle * Math.PI) / 180);
  const dice = Math.random();
  if (dice < 0.22) {
    // a drop that falls somewhere onto the page
    return [width * (0.5 + x * between(0, 0.34)), height * (0.5 + y * between(0, 0.34))];
  }
  // on the edge in that direction, or up to one and a half screens behind it: the farther, the straighter the front
  const edge = 1 / Math.max(Math.abs(x) / (width / 2), Math.abs(y) / (height / 2));
  const way = edge + (dice < 0.5 ? 0 : between(0.2, 1.5) * Math.min(width, height));
  return [width / 2 + x * way, height / 2 + y * way];
};

type Water = Record<
  "seed" | "bay" | "ripple" | "twist" | "warp" | "bays" | "waves" | "tongues" | "swell" | "crystal" | "swellX" | "swellY",
  number
>;
type Tide = {
  length: number;
  tide: number;
  spray: number;
  shore: number;
  pace: (time: number) => number;
  water: Water;
  look: Record<string, number>;
};

const chance = (share: number): boolean => Math.random() < share;

const rollTide = (small: boolean): Tide => {
  const depth = small ? 0.5 : 1;

  // one kind of water leads, a second one can join in; together they always reach equally far
  const kinds = ["tongues", "swell", "crystal"].sort(() => Math.random() - 0.5);
  const leads = chance(0.8) ? kinds[0] : "";
  const joins = chance(0.35) ? kinds[1] : "";
  const share = (kind: string): number => (kind === leads ? between(0.5, 1.1) : kind === joins ? between(0.2, 0.5) : 0);
  const mix = {
    bays: between(0.45, 1.1),
    waves: between(0.15, 0.55),
    tongues: share("tongues") * 0.8,
    swell: share("swell"),
    crystal: share("crystal") * 0.6,
  };
  const strength = between(1.15, 1.6) / Object.values(mix).reduce((sum, part) => sum + part, 0);
  for (const kind of Object.keys(mix) as (keyof typeof mix)[]) mix[kind] *= strength;
  const angle = between(0, Math.PI);
  const wave = (Math.PI * 2) / (between(170, 380) * depth);

  // rhythm: how evenly it runs, and one to three surges in which it hurries and holds back
  const even = between(0.6, 0.9); // it is under way at once, without a slow start
  const surges = Math.floor(between(1, 4));
  const surge = between(0, 0.22) / (Math.PI * 2 * surges);
  const pace = (time: number): number => {
    const t = clamp(time);
    const u = t - surge * Math.sin(Math.PI * 2 * surges * t);
    return even * u + (1 - even) * u * u * (3 - 2 * u);
  };

  // the second colour: everywhere a little, in large patches, or one colour in front and the other behind
  const parted = chance(0.45);

  return {
    length: small ? between(1700, 2100) : between(2000, 2500), // ms
    tide: between(50, 125) * depth, // px; how far the water reaches to both sides
    spray: between(110, 230) * depth, // px; depth in front
    shore: between(90, 200) * depth, // px; depth of the wake
    pace,
    water: {
      seed: between(5, 200),
      bay: between(150, 430) * depth, // px; size of the bays
      ripple: between(60, 130) * depth, // px; size of the waves
      twist: between(-1.6, 1.6), // how much the current turns
      warp: between(0, 170) * depth, // px; how much it bends
      ...mix,
      swellX: Math.cos(angle) * wave,
      swellY: Math.sin(angle) * wave,
    },
    look: {
      reachOut: between(0.8, 1.9), // length of the streamers
      curl: between(0, 1.5), // how far they are bent
      herding: between(0.1, 1.1), // how much large tiles gather
      large: chance(0.3) ? 0 : between(0.01, 0.06), // share of the largest tiles, of the next size, of dust
      middle: between(0.06, 0.26),
      dust: between(0.2, 0.7),
      bricks: chance(0.45) ? 0 : between(0.08, 0.4), // pairs of tiles, lying or standing
      brickWay: chance(0.5) ? between(0, 0.15) : between(0.4, 1),
      order: chance(0.5) ? 0 : between(0.25, 0.6), // how much of it is woven instead of scattered
      sparks: between(0.02, 0.1), // share of tiles in the accents
      round_: chance(0.35) ? 0 : between(0.1, 0.65), // share of diamonds, discs and crosses
      vein: chance(0.4) ? 0 : between(0.25, 0.75), // how strongly the accent runs through in veins
      contrast: between(0.16, 0.42), // how different the shades are
      duet: between(0.3, 0.6), // share of the secondary colour
      patchy: parted ? between(0.1, 0.5) : between(0.6, 1.5),
      depthy: parted ? between(0.45, 1) * (chance(0.5) ? 1 : -1) : between(-0.2, 0.2),
      crest: chance(0.5) ? 1 : 0, // the colour of the light on the crest and of the contour lines
      linesTwo: chance(0.5) ? 1 : 0,
      lines: Math.floor(between(0, 5)), // contour lines
    },
  };
};

const isSmall = (): boolean => window.innerWidth < SMALL;

// How many dots of the canvas make one CSS pixel. A dot is always a whole number of dots of the screen (two on a sharp
// one), so the browser enlarges it without blur and a phone draws a quarter of its area.
const finest = (): number => {
  const ratio = window.devicePixelRatio || 1;
  if (coarse) return isSmall() ? Math.min(1, ratio / 2) : 0.5;
  return ratio >= 2 ? ratio / 2 : ratio;
};

const sizeMosaic = ({ canvas, gl, at }: Mosaic, dots: number): void => {
  const width = document.documentElement.clientWidth;
  const height = window.innerHeight;
  const wide = Math.ceil(width * dots - 0.01);
  const high = Math.ceil(height * dots - 0.01);
  if (canvas.width !== wide) canvas.width = wide; // setting it, even to the same value, costs a new buffer
  if (canvas.height !== high) canvas.height = high;
  canvas.style.width = `${canvas.width / dots}px`;
  canvas.style.height = `${canvas.height / dots}px`;
  gl.viewport(0, 0, canvas.width, canvas.height);
  gl.clearColor(0, 0, 0, 0);
  gl.clear(gl.COLOR_BUFFER_BIT);
  gl.uniform2f(at("size"), canvas.width, canvas.height);
  gl.uniform1f(at("dots"), dots);
  gl.uniform1f(at("unit"), Math.max(2, Math.round((isSmall() ? UNIT_SMALL : UNIT) * dots)));
};

let coarse = false; // this device was too slow for the full resolution, or draws without a graphics card

// the canvas goes into the page together with the new theme, so it is part of the new picture and stays live
const placeMosaic = (tiles: Mosaic): void => {
  sizeMosaic(tiles, finest());
  document.body.append(tiles.canvas);
};

// noise() of the shader
const noiseAt = (x: number, y: number): number => {
  const col = Math.floor(x);
  const row = Math.floor(y);
  const fx = x - col;
  const fy = y - row;
  const u = fx * fx * (3 - 2 * fx);
  const v = fy * fy * (3 - 2 * fy);
  const at = (c: number, r: number): number => grain[((r & 255) * 256 + (c & 255)) * 4]!;
  const upper = at(col, row) * (1 - u) + at(col + 1, row) * u;
  const lower = at(col, row + 1) * (1 - u) + at(col + 1, row + 1) * u;
  return (upper * (1 - v) + lower * v) / 255;
};

const zigzag = (value: number): number => Math.abs((value - Math.floor(value)) * 2 - 1) * 2 - 1;

// front() of the shader without the distance: how far the water reaches at a place, from -1 to 1
const frontAt = (water: Water, time: number) => (dx: number, dy: number, far: number): number => {
  const { seed, bay, ripple, twist, warp } = water;
  const turn = (twist * far) / 900 + time * twist * 0.5;
  const cos = Math.cos(turn);
  const sin = Math.sin(turn);
  let x = cos * dx - sin * dy;
  let y = sin * dx + cos * dy;
  const bendX = noiseAt(x / 170 + seed, y / 170 + seed) - 0.5;
  const bendY = noiseAt(x / 170 + seed + 41, y / 170 + seed + 41) - 0.5;
  x += warp * bendX;
  y += warp * bendY;
  const wx = 0.8 * x - 0.6 * y;
  const wy = 0.6 * x + 0.8 * y;
  const slow = noiseAt(x / bay + seed, y / bay + time * 1.3) * 2 - 1;
  let sum = slow * water.bays;
  sum += (noiseAt(wx / ripple + time * 2.4, wy / ripple + seed - time * 1.5) * 2 - 1) * water.waves;
  if (water.tongues) {
    const ridge = noiseAt(wx / (bay * 0.62) + seed + 17, wy / (bay * 0.62) - time * 1.1) * 2 - 1;
    sum += (1 - Math.abs(ridge) * 3) * water.tongues;
  }
  if (water.swell) sum += Math.sin(x * water.swellX + y * water.swellY + time * 3.5 + slow * 1.6 + seed) * water.swell;
  if (water.crystal) {
    sum +=
      (zigzag((wx + wy * 0.35) / (bay * 0.9) + seed - time * 0.5) + zigzag((wy - wx * 0.5) / (bay * 0.57) + time * 0.4)) *
      water.crystal;
  }
  return Math.min(1, Math.max(-1, sum));
};

// What is still the old page, as rows of rectangles on whole pixels.
const oldPage = ({ x, y, width, height }: Stage, radius: number, tide: number, step: number, reachAt: ReturnType<typeof frontAt>): string => {
  const inner = radius - tide;
  const outer = radius + tide;
  const isOld = (dx: number, dy: number): boolean => {
    const far = Math.hypot(dx, dy);
    if (far <= inner) return false;
    return far >= outer || far - radius - tide * reachAt(dx, dy, far) > 0;
  };
  let d = "";
  let rows = ""; // the same row again only makes the last one higher
  let top = 0;
  const flush = (bottom: number): void => {
    if (rows) d += rows.replaceAll("t", String(top)).replaceAll("b", String(bottom));
  };
  for (let row = 0; row < height; row += step) {
    let line = "";
    let from = -1;
    for (let col = 0; col < width; col += step) {
      const old = isOld(col + step / 2 - x, row + step / 2 - y);
      if (old && from < 0) from = col;
      if (!old && from >= 0) {
        line += `M${from} tH${col}VbH${from}Z`;
        from = -1;
      }
    }
    if (from >= 0) line += `M${from} tH${Math.ceil(width) + step}VbH${from}Z`;
    if (line === rows && row > 0) continue;
    flush(row);
    rows = line;
    top = row;
  }
  flush(Math.ceil(height) + step);
  return `path("${d || "M0 0Z"}")`;
};

const playTiles = (tiles: Mosaic, before: Palette, accents: readonly string[]): Animation[] => {
  const { gl, at } = tiles;
  const stage = readStage();
  const { width, height } = stage;
  const box = probe?.getBoundingClientRect(); // the canvas starts at the window, the stage may start above it
  const shift = [stage.x - (box?.left ?? stage.x), stage.y - (box?.top ?? stage.y)] as const;
  const [left, top] = rollOrigin(document.documentElement.clientWidth, window.innerHeight);
  const x = left + shift[0];
  const y = top + shift[1];

  const small = isSmall();
  const core = small ? CORE_SMALL : CORE;
  const { length, tide, spray, shore, pace, water, look } = rollTide(small);
  const after = readPalette(accents);

  // radius: the middle of the front; reach: how far it swings, less close to the origin
  const near = Math.hypot(Math.max(0, -x, x - width), Math.max(0, -y, y - height));
  const far = Math.hypot(Math.max(x, width - x), Math.max(y, height - y));
  // The spray is in the window from the very first picture: the place the water reaches first decides where it starts.
  let soonest = 0;
  if (near > 0) {
    const ahead = frontAt(water, 0);
    soonest = Infinity;
    for (let row = 0; row <= height; row += 24) {
      for (let col = 0; col <= width; col += 24) {
        const way = Math.hypot(col - x, row - y);
        soonest = Math.min(soonest, way - tide * ahead(col - x, row - y, way));
      }
    }
  }
  const start = soonest - core - spray * 0.3;
  const full = far + tide + core + shore * 1.7;
  const radius = (time: number): number => start + (full - start) * pace(time);
  const reach = (now: number): number => tide * clamp(now / (tide * 3));

  gl.uniform2f(at("origin"), left, top);
  gl.uniform1f(at("core"), core);
  gl.uniform1f(at("spray"), spray);
  gl.uniform1f(at("shore"), shore);
  gl.uniform1f(at("rays"), Math.max(260, near + (far - near) * 0.45) / (between(22, 48) * (small ? 0.6 : 1))); // equally fine at any distance
  for (const [name, value] of Object.entries({ ...water, ...look })) gl.uniform1f(at(name), value);
  for (const [name, value] of [
    ["oldMain", before.main],
    ["newMain", after.main],
    ["oldTwo", before.two],
    ["newTwo", after.two],
    ["oldSpark", before.spark],
    ["newSpark", after.spark],
    ["oldGlint", before.glint],
    ["newGlint", after.glint],
    ["oldBack", before.back],
    ["newBack", after.back],
  ] as const) gl.uniform3f(at(name), ...value);
  const [uRadius, uTide, uTime] = [at("radius"), at("tide"), at("time")];

  // An animation that only holds the cut, it is exchanged for every picture. As long as it exists the transition stays open.
  const cut = { ...stage, x, y };
  const shape = (time: number): Keyframe => {
    const middle = radius(time);
    return { clipPath: oldPage(cut, middle, reach(middle), small ? STEP_SMALL : STEP, frontAt(water, time)) };
  };
  const first = shape(0);
  const hold = document.documentElement.animate([first, first], { duration: length, fill: "both", pseudoElement: onOld });
  hold.pause();
  const generation = token;

  // Cut and canvas are set in the same picture, so one can never run ahead of the other. A picture that comes late moves
  // the tide on by two pictures at most: it slows down for a moment instead of jumping.
  let elapsed = 0;
  let begin = 0;
  let last = 0;
  const gaps: number[] = [];

  const draw = (now: number): void => {
    if (generation !== token) return;
    begin ||= now;
    if (last) gaps.push(now - last);
    elapsed += last ? Math.min(now - last, 34 + (now - begin) / 20) : 0; // on a really slow device it may jump in the end
    last = now;
    const time = clamp(elapsed / length);
    const middle = radius(time);
    const picture = shape(time);
    (hold.effect as KeyframeEffect).setKeyframes([picture, picture]);
    gl.uniform1f(uRadius, middle);
    gl.uniform1f(uTide, reach(middle));
    gl.uniform1f(uTime, time);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (time < 1) requestAnimationFrame(draw);
    else {
      hold.finish();
      // decided afterwards: a change of the resolution on the way would be seen as a hitch
      if ((gaps.sort((a, b) => a - b)[gaps.length >> 1] ?? 0) > SLOW_MS) coarse = true;
    }
  };
  draw(performance.now()); // the first picture belongs to the first frame
  return [hold];
};

const clamp = (value: number): number => Math.min(1, Math.max(0, value));

const playWave = (): Animation[] => {
  const root = document.documentElement;
  const { x, y, width, height } = readStage();
  // far enough that even a trough is past the farthest corner
  const full = (Math.hypot(Math.max(x, width - x), Math.max(y, height - y)) + 8) / (1 - SWELL);

  const phase = Math.random() * Math.PI * 2; // no two waves are the same
  const page = `M-99-99H${width + 99}V${height + 199}H-99Z`;
  // an edge that starts later also swells a little later, so the crest is thicker here and thinner there
  const edge = (time: number, delay: number): string =>
    outline(x, y, full * run((time - delay) / (1 - BACK)), time, phase + delay * 1.6);

  const front: Keyframe[] = [];
  const back: Keyframe[] = [];
  for (let step = 0; step <= STEPS; step++) {
    const time = step / STEPS;
    front.push({ clipPath: `path(evenodd, "${page}${EDGES.map((delay) => edge(time, delay)).join("")}")` });
    back.push({ clipPath: `path("${edge(time, BACK)}")` });
  }

  const timing = { duration: WAVE_MS, easing: "linear", fill: "both" } as const;
  return [
    root.animate(front, { ...timing, pseudoElement: onOld }),
    root.animate(back, { ...timing, pseudoElement: onNew }),
  ];
};

export const toggleTheme = (): void => {
  if (armed || switching) return;
  armed = true;
  queueMicrotask(() => {
    armed = false;
  });
  const next: Theme = currentTheme() === "dark" ? "light" : "dark";
  storeTheme(next);

  if (!canTransition()) {
    applyTheme(next);
    return;
  }

  const reveal = readReveal();
  const style = clipStyle();
  const generation = ++token;
  switching = true;
  const root = document.documentElement;
  root.dataset.vt = "wave";
  style.textContent = BASE_RULE;
  markOrigin();

  let transition: ViewTransition;
  const tiles = reveal === "tiles" ? readyMosaic() : null;
  const accents = rollAccents();
  const before = tiles && readPalette(accents);
  if (tiles && before) {
    root.dataset.vt = "tiles";
    // behind the old page lies its own colour, so nothing shines through at the rim of the window
    const [red, green, blue] = before.back.map((value) => Math.round(value * 255));
    style.textContent += `:root[data-vt]::view-transition-image-pair(root){background:rgb(${red} ${green} ${blue})}`;
  }
  const update = () => {
    applyTheme(next);
    if (tiles) placeMosaic(tiles);
  };
  const supportsTypes = CSS.supports("selector(:active-view-transition-type(theme))");
  try {
    transition = supportsTypes
      ? document.startViewTransition({ update, types: ["theme"] })
      : document.startViewTransition(update);
  } catch {
    release(generation);
    applyTheme(next);
    return;
  }

  transition.ready.then(
    () => {
      if (generation !== token) return;
      try {
        liveAnims = tiles && before ? playTiles(tiles, before, accents) : playWave();
      } catch {
        transition.skipTransition();
      }
    },
    () => release(generation),
  );

  transition.finished.then(
    () => release(generation),
    () => release(generation),
  );
  // never cut a running reveal off: skipping finishes the switch cleanly, a bare release would pop the new theme in
  window.setTimeout(() => {
    if (generation !== token) return;
    transition.skipTransition();
    release(generation);
  }, SAFETY_MS);
};

export const morphScope = (element: HTMLElement, update: () => void): void => {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    update();
    return;
  }
  const scoped = (
    element as HTMLElement & {
      startViewTransition?: (callback: () => void) => ViewTransition;
    }
  ).startViewTransition;
  if (typeof scoped === "function") {
    const mark = element.querySelector<HTMLElement>("[data-mark]");
    if (mark) mark.style.viewTransitionName = "mark";
    let transition: ViewTransition;
    try {
      transition = scoped.call(element, update);
    } catch {
      if (mark) mark.style.viewTransitionName = "none";
      update();
      return;
    }
    const clear = (): void => {
      if (mark) mark.style.viewTransitionName = "none";
    };
    transition.finished.then(clear, clear);
    return;
  }
  morphElement(element, update);
};

export const crossDocumentClick = (event: {
  metaKey: boolean;
  altKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  button: number;
  preventDefault: () => void;
  currentTarget: HTMLAnchorElement;
}): void => {
  if (event.metaKey || event.altKey || event.ctrlKey || event.shiftKey || event.button !== 0) return;
  event.preventDefault();
  window.location.assign(event.currentTarget.href);
};

const morphElement = (element: HTMLElement, update: () => void): void => {
  if (switching) return;
  if (!canTransition()) {
    update();
    return;
  }
  const generation = ++token;
  switching = true;
  element.style.viewTransitionName = "studio-window";
  const done = (): void => {
    if (generation !== token) return;
    token += 1;
    switching = false;
    element.style.viewTransitionName = "none";
  };
  let transition: ViewTransition;
  try {
    transition = document.startViewTransition(update);
  } catch {
    done();
    update();
    return;
  }
  transition.finished.then(done, done);
  window.setTimeout(done, 900);
};

export const followSystemTheme = (): (() => void) => {
  const media = window.matchMedia("(prefers-color-scheme: dark)");
  const onChange = (event: MediaQueryListEvent): void => {
    if (switching || storedTheme()) return;
    applyTheme(event.matches ? "dark" : "light");
  };
  media.addEventListener("change", onChange);
  return () => media.removeEventListener("change", onChange);
};

const SUN =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="4"></circle><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"></path></svg>';

const MOON =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"></path></svg>';

let listening = false;
let stopSystem: (() => void) | null = null;

const defineElements = (): void => {
  if (typeof HTMLElement === "undefined" || typeof customElements === "undefined") return;

  class AppIcon extends HTMLElement {
    static get observedAttributes(): string[] {
      return ["name"];
    }

    connectedCallback(): void {
      this.draw();
    }

    attributeChangedCallback(): void {
      this.draw();
    }

    private draw(): void {
      const name = this.getAttribute("name") === "moon" ? "moon" : "sun";
      if (this.dataset.drawn === name) return;
      this.dataset.drawn = name;
      this.innerHTML = name === "moon" ? MOON : SUN;
    }
  }

  if (!customElements.get("app-icon")) customElements.define("app-icon", AppIcon);
};

// so the first click does not have to wait for the graphics card
const warmUp = (event: Event): void => {
  const button = event.target instanceof Element ? event.target.closest("button.theme") : null;
  if (!button || button.getAttribute("reveal") !== "tiles" || !canTransition()) return;
  startMosaic();
};

const themeButtonFrom = (event: Event): HTMLButtonElement | null => {
  const target = event.target;
  const node = target instanceof Element ? target : target instanceof Node ? target.parentElement : null;
  const button = node?.closest("button.theme");
  return button instanceof HTMLButtonElement ? button : null;
};

const onThemeClick = (event: Event): void => {
  const button = themeButtonFrom(event);
  if (!button) return;
  event.preventDefault();
  pressedButton = button;
  toggleTheme();
};

const boundButtons = new WeakSet<HTMLButtonElement>();

const bindThemeButton = (button: HTMLButtonElement): void => {
  if (boundButtons.has(button)) return;
  boundButtons.add(button);
  button.type = "button";
  button.addEventListener("click", onThemeClick);
};

const bindThemeButtons = (): void => {
  document.querySelectorAll<HTMLButtonElement>("button.theme").forEach(bindThemeButton);
};

export const defineThemeButton = (): void => {
  defineElements();
  if (typeof document === "undefined") return;
  bindThemeButtons();
  if (!listening) {
    listening = true;
    document.addEventListener("click", onThemeClick, true);
    new MutationObserver(bindThemeButtons).observe(document.documentElement, {
      childList: true,
      subtree: true,
    });
  }
  stopSystem ??= followSystemTheme();
  applyTheme(currentTheme());
};

if (typeof document !== "undefined") {
  for (const type of ["pointerover", "pointerdown", "focusin"]) document.addEventListener(type, warmUp, { passive: true });
  // a finger does not hover first, so everything is prepared as soon as the page has nothing else to do
  const prepare = (): void => {
    if (document.querySelector('button.theme[reveal="tiles"]') && canTransition()) startMosaic();
  };
  const idle = (): void => {
    if ("requestIdleCallback" in window) window.requestIdleCallback(prepare, { timeout: 3000 });
    else setTimeout(prepare, 800);
  };
  if (document.readyState === "complete") idle();
  else window.addEventListener("load", idle, { once: true });
}

if (typeof document !== "undefined" && !listening) {
  listening = true;
  document.addEventListener("click", onThemeClick, true);
}