/* Draw a scene in the browser from its `geometry` (scene_authoring.geometry):
 * each card a textured quad at its world corners, under the scene's
 * perspective camera, with the composer's tint, light and fog. Orbit, pan,
 * zoom and depth colouring cost no server round trip; the server render
 * remains the reference picture. */
(() => {
  'use strict';
  const VS = `#version 300 es
  in vec3 pos; in vec2 st;
  uniform mat4 view_proj;
  out vec2 v_st; out float v_z;
  void main(){ v_st=st; v_z=pos.z; gl_Position=view_proj*vec4(pos,1.0); }`;
  const FS = `#version 300 es
  precision highp float;
  in vec2 v_st; in float v_z;
  uniform sampler2D tex; uniform vec2 repeat; uniform bool flip; uniform vec4 clip;
  uniform vec3 tint; uniform float opacity; uniform vec3 fog_color; uniform vec2 fog; // distance, max
  uniform int mode; uniform vec2 depth_range; uniform vec3 mark; uniform vec4 card_haze; uniform bool own_haze;
  out vec4 color;
  vec3 ramp(float t){ return mix(vec3(0.22,0.44,0.60), vec3(0.98,0.75,0.29), t); }
  void main(){
    if(v_st.x<clip.x||v_st.x>=clip.z||v_st.y<clip.y||v_st.y>=clip.w) discard;
    vec2 st=v_st; if(flip) st.x=1.0-st.x;
    // The texture wraps (REPEAT): no fract, whose jump at a tile seam would
    // pick the smallest mip there.
    vec4 texel=texture(tex, st*repeat);
    float a=texel.a*opacity; if(a<=0.0) discard;
    // The composer works in sRGB values: multiply, then blend toward fog.
    vec3 rgb=texel.rgb*tint;
    // A room's card carries its own haze (as the game draws it); a study's
    // cards take the scene's fog at their depth.
    if(own_haze) rgb=mix(rgb,card_haze.rgb,card_haze.a);
    else { float f=clamp(-v_z/fog.x,0.0,fog.y); rgb=mix(rgb,fog_color,f); }
    if(mode==1){ float t=clamp((v_z-depth_range.x)/max(depth_range.y-depth_range.x,1e-3),0.0,1.0); rgb=mix(rgb,ramp(t),0.75); }
    if(mark.r>=0.0) rgb=mix(rgb,mark,0.3);
    color=vec4(rgb*a,a);
  }`;
  const LINE_VS = `#version 300 es
  in vec3 pos; uniform mat4 view_proj; void main(){ gl_Position=view_proj*vec4(pos,1.0); gl_PointSize=9.0; }`;
  const LINE_FS = `#version 300 es
  precision highp float; uniform vec4 col; out vec4 color; void main(){ color=col; }`;

  function shader(gl, type, src){ const s=gl.createShader(type); gl.shaderSource(s,src); gl.compileShader(s);
    if(!gl.getShaderParameter(s,gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s)); return s; }
  function program(gl, vs, fs){ const p=gl.createProgram(); gl.attachShader(p,shader(gl,gl.VERTEX_SHADER,vs)); gl.attachShader(p,shader(gl,gl.FRAGMENT_SHADER,fs));
    gl.linkProgram(p); if(!gl.getProgramParameter(p,gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p)); return p; }
  const hex = h => { const n=parseInt((h||'#ffffff').slice(1),16); return [(n>>16&255)/255,(n>>8&255)/255,(n&255)/255]; };
  const sub=(a,b)=>[a[0]-b[0],a[1]-b[1],a[2]-b[2]], dot=(a,b)=>a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
  const cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];

  class SceneView {
    constructor(canvas){
      this.canvas=canvas; const gl=canvas.getContext('webgl2',{premultipliedAlpha:true,antialias:true});
      if(!gl) throw Error('WebGL2 is not available in this browser');
      this.gl=gl; this.prog=program(gl,VS,FS); this.lines=program(gl,LINE_VS,LINE_FS);
      this.textures=new Map(); this.alpha=new Map(); this.geo=null; this.cam=null; this.authored=null;
      this.mode=0; this.showUnsupported=true; this.selected=''; this.depthRange=[0,0];
      this.vbo=gl.createBuffer(); this.lbo=gl.createBuffer();
      this.onSelect=()=>{}; this.onMove=null; this._bind();
    }
    known(){ return [...this.textures.keys()]; }
    async setGeometry(geo){
      const gl=this.gl; const loads=[];
      for(const [key,url] of Object.entries(geo.textures||{})){
        loads.push((async()=>{ const img=new Image(); img.src=url; await img.decode();
          const t=gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D,t);
          gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL,false);
          gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,img);
          gl.generateMipmap(gl.TEXTURE_2D);
          gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR_MIPMAP_LINEAR);
          gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.REPEAT); gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.REPEAT);
          this.textures.set(key,t);
          // Alpha for picking: a small copy is enough to find opaque pixels.
          const c=document.createElement('canvas'); const s=Math.min(1,256/Math.max(img.width,img.height));
          c.width=Math.max(1,Math.round(img.width*s)); c.height=Math.max(1,Math.round(img.height*s));
          const x=c.getContext('2d',{willReadFrequently:true}); x.drawImage(img,0,0,c.width,c.height);
          this.alpha.set(key,{w:c.width,h:c.height,data:x.getImageData(0,0,c.width,c.height).data});
        })());
      }
      await Promise.all(loads);
      const sameScene=this.geo && this.authored && JSON.stringify(this.authored)===JSON.stringify(geo.camera);
      this.geo=geo;
      if(!sameScene){ this.authored={...geo.camera}; this.cam={...geo.camera,target:[...geo.camera.target]}; }
      const zs=geo.cards.flatMap(c=>c.corners.map(p=>p[2]));
      this.depthRange=zs.length?[Math.min(...zs),Math.max(...zs)]:[0,0];
      this.flags=new Map((geo.unsupported||[]).map(u=>[u.id,u]));
      this.draw();
    }
    resetCamera(){ if(this.authored){ this.cam={...this.authored,target:[...this.authored.target]}; this.draw(); } }
    setMode(depth){ this.mode=depth?1:0; this.draw(); }
    setShowUnsupported(on){ this.showUnsupported=on; this.draw(); }
    setShowOverlay(on){ this.showOverlay=on; this.draw(); }
    select(id){ this.selected=id; this.draw(); }
    // Camera basis as the composer's Camera.project: back, right, up.
    basis(){
      const c=this.cam, yaw=c.yaw*Math.PI/180, pitch=c.pitch*Math.PI/180;
      const back=[Math.sin(yaw)*Math.cos(pitch),Math.sin(pitch),Math.cos(yaw)*Math.cos(pitch)];
      const right=[Math.cos(yaw),0,-Math.sin(yaw)]; const up=cross(back,right);
      const distance=c.view_height/(2*Math.tan(c.fov*Math.PI/360));
      const target=[c.target[0],c.target[1],0]; const eye=target.map((v,i)=>v+back[i]*distance);
      return {back,right,up,distance,target,eye};
    }
    matrix(){
      const {back,right,up,eye,distance}=this.basis(); const c=this.cam;
      const w=this.canvas.width,h=this.canvas.height, aspect=w/h;
      const view=[right[0],up[0],back[0],0, right[1],up[1],back[1],0, right[2],up[2],back[2],0,
        -dot(right,eye),-dot(up,eye),-dot(back,eye),1];
      const near=Math.max(1,c.near||1), far=distance+60000;
      let proj;
      if((c.projection||'perspective')==='perspective'){
        const f=1/Math.tan(c.fov*Math.PI/360);
        proj=[f/aspect,0,0,0, 0,f,0,0, 0,0,(far+near)/(near-far),-1, 0,0,2*far*near/(near-far),0];
      } else {
        const hh=c.view_height/2, hw=hh*aspect;
        proj=[1/hw,0,0,0, 0,1/hh,0,0, 0,0,-2/(far-near),0, 0,0,-(far+near)/(far-near),1];
      }
      const m=new Array(16).fill(0);
      for(let i=0;i<4;i++) for(let j=0;j<4;j++) for(let k=0;k<4;k++) m[j*4+i]+=proj[k*4+i]*view[j*4+k];
      return m;
    }
    /** Far to near by the camera depth of each card's centre, then paint, then order. */
    order(){
      const {back,eye}=this.basis();
      return this.geo.cards.map((c,i)=>{ const m=c.corners.reduce((a,p)=>[a[0]+p[0]/4,a[1]+p[1]/4,a[2]+p[2]/4],[0,0,0]);
        return {c,i,d:dot(sub(m,eye),back)}; })
        .sort((a,b)=>(a.d-b.d)||(a.c.paint-b.c.paint)||(a.i-b.i)).map(x=>x.c);
    }
    draw(){
      const gl=this.gl, cv=this.canvas; if(!this.geo) return;
      const r=cv.getBoundingClientRect(); const dpr=window.devicePixelRatio||1;
      const w=Math.max(1,Math.round(r.width*dpr)), h=Math.max(1,Math.round(r.width*dpr*9/16));
      if(cv.width!==w||cv.height!==h){ cv.width=w; cv.height=h; }
      gl.viewport(0,0,w,h);
      const bg=this.geo.background?hex(this.geo.background[0]):[0.1,0.12,0.14];
      gl.clearColor(bg[0],bg[1],bg[2],1); gl.clear(gl.COLOR_BUFFER_BIT);
      gl.enable(gl.BLEND); gl.blendFunc(gl.ONE,gl.ONE_MINUS_SRC_ALPHA); gl.disable(gl.DEPTH_TEST);
      const vp=this.matrix(); const p=this.prog; gl.useProgram(p);
      const U=n=>gl.getUniformLocation(p,n);
      gl.uniformMatrix4fv(U('view_proj'),false,vp);
      const fog=this.geo.fog; gl.uniform3fv(U('fog_color'),hex(fog.color)); gl.uniform2f(U('fog'),fog.distance,fog.max);
      gl.uniform1i(U('mode'),this.mode); gl.uniform2f(U('depth_range'),...this.depthRange);
      const ambient=this.geo.ambient||[1,1,1];
      const posL=gl.getAttribLocation(p,'pos'), stL=gl.getAttribLocation(p,'st');
      gl.bindBuffer(gl.ARRAY_BUFFER,this.vbo);
      gl.enableVertexAttribArray(posL); gl.enableVertexAttribArray(stL);
      gl.vertexAttribPointer(posL,3,gl.FLOAT,false,20,0); gl.vertexAttribPointer(stL,2,gl.FLOAT,false,20,12);
      for(const c of this.order()){
        const t=this.textures.get(c.texture); if(!t) continue;
        const [a,b,cc,d]=c.corners;
        // Corners: top-left, top-right, bottom-right, bottom-left; st y down.
        const verts=new Float32Array([...a,0,0, ...b,1,0, ...cc,1,1, ...a,0,0, ...cc,1,1, ...d,0,1]);
        gl.bufferData(gl.ARRAY_BUFFER,verts,gl.STREAM_DRAW);
        gl.bindTexture(gl.TEXTURE_2D,t);
        gl.uniform2f(U('repeat'),c.repeat[0],c.repeat[1]); gl.uniform1i(U('flip'),c.flip?1:0);
        const clip=c.clip||[0,0,1,1]; gl.uniform4f(U('clip'),...clip);
        const tint=hex(c.tint); gl.uniform3f(U('tint'),tint[0]*ambient[0],tint[1]*ambient[1],tint[2]*ambient[2]);
        gl.uniform1f(U('opacity'),c.opacity);
        gl.uniform1i(U('own_haze'),c.haze?1:0); if(c.haze) gl.uniform4f(U('card_haze'),...c.haze);
        const flag=this.showUnsupported&&this.flags.get(c.id);
        // Only a floating card is tinted; a loose one is outlined (overlay).
        gl.uniform3fv(U('mark'),flag&&flag.kind==='floating'?[0.95,0.15,0.15]:[-1,-1,-1]);
        gl.drawArrays(gl.TRIANGLES,0,6);
      }
      this.overlay(vp);
    }
    overlay(vp){
      const gl=this.gl, p=this.lines; gl.useProgram(p);
      gl.uniformMatrix4fv(gl.getUniformLocation(p,'view_proj'),false,vp);
      const col=gl.getUniformLocation(p,'col'), posL=gl.getAttribLocation(p,'pos');
      gl.bindBuffer(gl.ARRAY_BUFFER,this.lbo); gl.enableVertexAttribArray(posL); gl.vertexAttribPointer(posL,3,gl.FLOAT,false,12,0);
      const loop=(pts,rgba,kind)=>{ gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(pts.flat()),gl.STREAM_DRAW); gl.uniform4f(col,...rgba); gl.drawArrays(kind,0,pts.length); };
      if(this.showUnsupported) for(const u of this.flags.values()){
        const c=this.geo.cards.find(x=>x.id===u.id); if(!c) continue;
        const rgba=u.kind==='floating'?[1,.2,.2,1]:[1,.65,.15,1];
        loop(c.corners,rgba,gl.LINE_LOOP); loop([u.foot],rgba,gl.POINTS);
      }
      // A room's bounds, collision and doors, on its play plane.
      if(this.showOverlay!==false) for(const o of this.geo.overlay||[]){
        const [x,y,w,h]=o.rect, z=o.z??0;
        const rgba={room:[1,.86,.2,1],Solid:[.3,.85,1,.9],OneWayPlatform:[.4,1,.5,.9],LoadingZone:[1,.4,1,1]}[o.kind]||[1,1,1,1];
        if(o.kind==='OneWayPlatform') loop([[x,y,z],[x+w,y,z]],rgba,gl.LINES);
        else loop([[x,y,z],[x+w,y,z],[x+w,y-h,z],[x,y-h,z]],rgba,gl.LINE_LOOP);
      }
      const s=this.geo.cards.find(x=>x.id===this.selected); if(s) loop(s.corners,[1,.86,.46,1],gl.LINE_LOOP);
    }
    /** The topmost card with an opaque texel under canvas pixel (x, y). */
    pick(px,py){
      if(!this.geo) return '';
      const {right,up,back,eye,distance}=this.basis(); const c=this.cam;
      const w=this.canvas.clientWidth,h=this.canvas.clientWidth*9/16;
      const sx=(px/w-0.5)*2, sy=(0.5-py/h)*2, aspect=w/h, th=Math.tan(c.fov*Math.PI/360);
      let origin, dir;
      if((c.projection||'perspective')==='perspective'){ origin=eye; dir=[0,1,2].map(i=>right[i]*sx*th*aspect+up[i]*sy*th-back[i]); }
      else { const hh=c.view_height/2; origin=[0,1,2].map(i=>eye[i]+right[i]*sx*hh*aspect+up[i]*sy*hh); dir=back.map(v=>-v); }
      const order=this.order();
      for(let k=order.length-1;k>=0;k--){
        const card=order[k], [a,b,,d]=card.corners; const e1=sub(b,a), e2=sub(d,a), n=cross(e1,e2);
        const den=dot(n,dir); if(Math.abs(den)<1e-9) continue;
        const t=dot(n,sub(a,origin))/den; if(t<=0) continue;
        const hit=origin.map((v,i)=>v+dir[i]*t), rel=sub(hit,a);
        let s=dot(rel,e1)/dot(e1,e1), q=dot(rel,e2)/dot(e2,e2);
        if(s<0||s>=1||q<0||q>=1) continue;
        const clip=card.clip||[0,0,1,1]; if(s<clip[0]||s>=clip[2]||q<clip[1]||q>=clip[3]) continue;
        if(card.flip) s=1-s;
        const al=this.alpha.get(card.texture); if(!al) continue;
        const u=(s*card.repeat[0])%1, v=(q*card.repeat[1])%1;
        if(al.data[(Math.min(al.h-1,Math.floor(v*al.h))*al.w+Math.min(al.w-1,Math.floor(u*al.w)))*4+3]>=128) return card.id;
      }
      return '';
    }
    /** World units per CSS pixel at camera depth of world z (front view). */
    unitsPerPixel(z){
      const c=this.cam; let u=c.view_height/(this.canvas.clientWidth*9/16);
      if((c.projection||'perspective')==='perspective'){ const d=c.view_height/(2*Math.tan(c.fov*Math.PI/360)); u*=(d-z)/d; }
      return u;
    }
    _bind(){
      const cv=this.canvas; let drag=null;
      cv.addEventListener('contextmenu',e=>e.preventDefault());
      cv.addEventListener('pointerdown',e=>{
        const r=cv.getBoundingClientRect(); const x=e.clientX-r.left, y=e.clientY-r.top;
        const pan=e.button===1||e.button===2||e.shiftKey, orbit=e.altKey;
        let id='';
        if(!pan&&!orbit){ id=this.pick(x,y); this.selected=id; this.onSelect(id); this.draw(); }
        drag={x:e.clientX,y:e.clientY,pan,orbit:orbit||(!pan&&!id),id,cam:{...this.cam,target:[...this.cam.target]},moved:false};
        cv.setPointerCapture(e.pointerId);
      });
      cv.addEventListener('pointermove',e=>{
        if(!drag) return; const dx=e.clientX-drag.x, dy=e.clientY-drag.y; if(Math.hypot(dx,dy)>3) drag.moved=true;
        if(drag.pan){ const u=this.unitsPerPixel(0); this.cam.target=[drag.cam.target[0]-dx*u,drag.cam.target[1]+dy*u]; this.draw(); }
        else if(drag.orbit){ this.cam.yaw=Math.max(-74,Math.min(74,drag.cam.yaw+dx*0.25)); this.cam.pitch=Math.max(-74,Math.min(74,drag.cam.pitch-dy*0.25)); this.draw(); }
      });
      cv.addEventListener('pointerup',e=>{
        const d=drag; drag=null; if(!d||!d.moved||d.pan||d.orbit||!d.id||!this.onMove) return;
        const card=this.geo.cards.find(c=>c.id===d.id); if(!card||card.plane!=='xy'||this.cam.yaw||this.cam.pitch) return;
        const u=this.unitsPerPixel(card.corners[0][2]); this.onMove(d.id,(e.clientX-d.x)*u,-(e.clientY-d.y)*u);
      });
      cv.addEventListener('wheel',e=>{ e.preventDefault(); this.cam.view_height=Math.max(20,this.cam.view_height*Math.exp(e.deltaY*0.001)); this.draw(); },{passive:false});
      window.addEventListener('resize',()=>this.draw());
    }
  }
  window.SceneView=SceneView;
})();
