/* Source of truth: /api/scene-authoring, identical to the CLI request contract. */
(() => {
  'use strict';
  const $ = id => document.getElementById(id);
  const val = id => $(id).value;
  const num = id => Number(val(id));
  const put = (id, value) => { $(id).value = value; };
  let doc = null, revision = null, loadedName = '', selected = '', dirty = false, busy = false;
  let report = null, images = null, assets = [], assetInfo = null, hidden = new Set(), history = [], drag = null;
  let view = null, studyOverlay = [];
  try { view = new SceneView($('view')); } catch(e) { /* status shows it at first draw */ }
  function status(text, error=false) { $('status').textContent = text; $('status').classList.toggle('error', error); }
  function modified(value) { dirty = value; $('dirty').textContent = value ? 'Unsaved draft' : ''; }
  function option(select, value, label=value) { select.add(new Option(label, value)); }
  async function api(action, args={}) {
    if (location.protocol === 'file:') throw Error('Start the Asset Inspector server (python scripts/asset_inspector.py serve --open). Scene authoring needs its local API.');
    const response = await fetch('/api/scene-authoring', {method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify({action,...args})});
    const data = await response.json();
    if (!response.ok) throw Error(data.error || `HTTP ${response.status}`);
    return data;
  }
  async function run(task) {
    if (busy) return;
    busy = true; document.querySelectorAll('.compose button').forEach(b => b.disabled=true);
    try { await task(); } catch(e) { status(e.message, true); }
    finally { busy=false; document.querySelectorAll('.compose button').forEach(b => b.disabled=false); }
  }
  async function list() {
    const data=await api('list'); const old=val('scenes'); $('scenes').replaceChildren();
    for(const name of data.scenes) option($('scenes'),name);
    if(data.scenes.includes(loadedName)) put('scenes',loadedName); else if(data.scenes.includes(old)) put('scenes',old);
    else if(data.scenes.includes('noodle_temple_cistern')) put('scenes','noodle_temple_cistern');
  }
  const current=()=>doc?.cards.find(c=>c.id===selected);
  function select(id) {
    selected=id; const c=current(); put('cards',id); $('selected-fields').hidden=!c;
    $('selected').textContent=c ? `${c.id}\n${c.target}` : 'Select a card';
    if(c) {
      ['x','y','z'].forEach((k,i)=>put(k,c.pos[i]));
      for(const [key,value] of Object.entries({plane:c.plane??'xy',scale:c.scale??1,paint:c.paint??0,opacity:c.opacity??1,band:c.band??'scenery',tint:c.tint??'#ffffff'})) put(key,value);
      $('flip').checked=!!c.flip;
      $('support').replaceChildren(); option($('support'),'','Select support');
      for(const item of doc.cards) if(item.id!==c.id&&(item.plane??'xy')==='xy') option($('support'),item.id);
      const r=doc.supports?.find(x=>x.child===c.id); $('attachment').textContent=(c.plane??'xy')!=='xy'?'Support checks require XY cards.':r?`Attached to ${r.support}. Y, Z and paint follow the support.`:'Not attached.';
      if(r) {put('support',r.support); $('hanging').checked=!!r.hanging; put('overlap',r.overlap??4); put('root-band',r.root_band??12);}
      else {$('hanging').checked=false;put('overlap',4);put('root-band',12);}
    }
    outline(); view?.select(id);
  }
  function outline(){
    const polygon=$('selection').querySelector('polygon'); const row=report?.cards.find(c=>c.id===selected);
    if(!row) {polygon.setAttribute('points','');return;}
    $('selection').setAttribute('viewBox',`0 0 ${report.resolution.join(' ')}`);
    polygon.setAttribute('points',row.screen_quad.map(p=>p.join(',')).join(' '));
  }
  function refreshCards(){
    $('cards').replaceChildren(); $('bands').replaceChildren();
    for(const c of doc.cards) option($('cards'),c.id,`${c.id} · Z ${Math.round(c.pos[2])}`);
    for(const band of [...new Set(doc.cards.map(c=>c.band??'scenery'))].sort()) {
      const label=document.createElement('label'), cb=document.createElement('input');cb.type='checkbox';cb.checked=!hidden.has(band);
      cb.addEventListener('change',()=>{if(cb.checked) hidden.delete(band);else hidden.add(band);run(draw);});
      label.append(cb,document.createTextNode(band));$('bands').append(label);
    }
    select(doc.cards.some(c=>c.id===selected)?selected:'');
  }
  async function render(){
    if(!doc)return;
    status('Rendering source art…');
    const result=await api('render',{document:doc,resolution:[960,540],yaw:num('yaw'),pitch:num('pitch'),projection:val('projection'),time_ms:num('time'),hide:doc.cards.filter(c=>hidden.has(c.band??'scenery')).map(c=>c.id)});
    report=result.report;images=result;$('preview').src=$('depth').checked?result.depth:result.image;
    const image=new Image();image.src=result.pick;await image.decode();const cv=$('pick');cv.width=image.width;cv.height=image.height;cv.getContext('2d',{willReadFrequently:true}).drawImage(image,0,0);
    $('contacts').textContent=JSON.stringify(report.contacts,null,2);outline();
    const gaps=report.contacts.filter(c=>c.error||c.max_gap>0.75||c.coverage<0.98).length;
    status(`${doc.cards.length} cards · ${report.contacts.length} support checks · ${gaps} issues · preview only`);
  }
  /** Draw the draft in the browser: the server sends geometry and only the
   * frames the view does not hold yet. */
  async function draw(){
    if(!doc) return;
    if(!view) throw Error('This browser has no WebGL2; use Reference render.');
    status('Loading the scene…');
    const shown={...doc,cards:doc.cards.filter(c=>!hidden.has(c.band??'scenery'))};
    const geo=await api('geometry',{document:shown,known:view.known()});
    geo.overlay=studyOverlay;
    await view.setGeometry(geo);
    const list=$('unsupported'); list.replaceChildren();
    for(const u of geo.unsupported){
      const b=document.createElement('button'); b.className=u.kind;
      b.textContent=u.kind==='floating'?`${u.id} · floating`:`${u.id} · ground ${u.gap} behind`;
      b.onclick=()=>select(u.id); list.append(b);
    }
    const floating=geo.unsupported.filter(u=>u.kind==='floating').length;
    $('unsupported-title').textContent=`Unsupported feet (${floating} floating, ${geo.unsupported.length-floating} loose)`;
    const skipped=geo.skipped.length?` · ${geo.skipped.length} cards cannot be drawn: ${geo.skipped.map(s=>s.id).join(', ')}`:'';
    status(`${geo.cards.length} cards · ${floating} floating · ${geo.unsupported.length-floating} loose${skipped}`);
  }
  async function edit(ops){
    if(!doc)throw Error('Open or create a scene first.');
    status('Applying operations…');const result=await api('edit',{document:doc,operations:ops});
    history.push(doc); if(history.length>25)history.shift();doc=result.document;modified(true);refreshCards();await draw();
  }
  const esc=t=>String(t).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
  const mapLink=(world,room)=>`index.html#item/${encodeURIComponent('world:'+world)}?room=${encodeURIComponent(room)}`;
  const sceneLink=(study,world,room)=>`scene.html?scene=${encodeURIComponent(study)}&room=${encodeURIComponent(world+'/'+room)}`;
  /** A room's scenery as the game places it: read-only, from the room's cards. */
  async function openRoom(world,room){
    if(!view) throw Error('This browser has no WebGL2.');
    status(`Loading ${room}…`);
    const geo=await api('room_geometry',{world,room,known:view.known()});
    doc=null;revision=null;loadedName='';studyOverlay=[];modified(false);
    $('save').disabled=$('undo').disabled=true; if(geo.study) $('scenes').value=geo.study;
    await view.setGeometry(geo);
    $('cards').replaceChildren(); for(const c of geo.cards) option($('cards'),c.id,c.id); $('bands').replaceChildren();
    $('unsupported').replaceChildren(); $('unsupported-title').textContent='Unsupported feet (studies only)';
    $('context').innerHTML=`Room <strong>${esc(room)}</strong> in ${esc(world)}, as the game places its scenery: ${geo.cards.length} cards, read-only (write it with <code>scenery.sh apply</code>).`
      +(geo.study?` <a href="${sceneLink(geo.study,world,room)}">Edit the study with room collision</a>.`:' No study dresses it.')
      +` <a href="${mapLink(world,room)}">Show on the map</a>. Outlines: room (yellow), collision (blue), one-way (green), doors (pink).`;
    status(`${geo.cards.length} cards${geo.skipped.length?` · ${geo.skipped.length} cannot be drawn`:''}`);
  }
  async function open(name,isNew=false,roomContext=null){
    if(dirty&&!confirm('Discard unsaved changes?'))return;
    const r=await api(isNew?'new':'open',{name,...roomContext});
    $('save').disabled=$('undo').disabled=false;
    studyOverlay=r.overlay||[];
    const rooms=r.rooms||[];
    $('context').innerHTML=(roomContext?`Showing LDtk collision from <strong>${esc(roomContext.room)}</strong>. `:'')
      +(rooms.length?`Room context: ${rooms.map(x=>
        `<a href="${sceneLink(name,x.world,x.room)}">${esc(x.room)}</a> (<a href="scene.html?room=${encodeURIComponent(x.world+'/'+x.room)}">as placed</a>)`).join(', ')}`:'No room uses this study.');
    doc=r.document;revision=r.revision;loadedName=r.name;put('name',r.name);
    selected='';hidden.clear();history=[];put('yaw',doc.camera.yaw??0);put('pitch',doc.camera.pitch??0);put('projection',doc.camera.projection??'perspective');put('time',0);modified(isNew);refreshCards();$('preview').hidden=true;await draw();
  }
  async function inspect(target){
    status(`Inspecting ${target}…`);assetInfo=await api('asset',{target,thumbnail:true});
    const p=$('asset-detail');p.replaceChildren();const img=new Image();img.src=assetInfo.thumbnail;img.alt=target;
    const text=document.createElement('p');text.textContent=`${assetInfo.target} · ${assetInfo.size.join(' × ')} · ${assetInfo.role} · ${assetInfo.idle_frames} idle frames`;
    const a=document.createElement('a');a.href='/'+assetInfo.source;a.target='_blank';a.textContent='Open source module';p.append(img,text,a);
    put('place-id',target.replace(/^noodle_/,'').replaceAll('_','-'));status('Asset inspected. Choose a unique ID and place it.');
  }
  $('search-form').addEventListener('submit',e=>{e.preventDefault();run(async()=>{status('Searching source-ready registry…');const r=await api('assets',{query:val('query'),limit:100});assets=r.assets;$('assets').replaceChildren();for(const a of assets)option($('assets'),a.target,`${a.target} (${a.size?.join('×')??'inspect'})`);$('asset-count').textContent=`${r.total} matches; ${assets.length} shown${r.registry_failures.length?` · ${r.registry_failures.length} registry import failures`:''}`;status('Select an asset to inspect it.');});});
  $('assets').addEventListener('change',()=>run(()=>inspect(val('assets'))));
  $('place').onclick=()=>run(async()=>{if(!assetInfo)throw Error('Select an asset first.');const id=val('place-id');selected=id;await edit([{op:'place',id,target:assetInfo.target,pos:['place-x','place-y','place-z'].map(num)}]);});
  $('cards').onchange=()=>select(val('cards'));
  $('update').onclick=()=>run(()=>edit([{op:'set',id:selected,changes:{pos:['x','y','z'].map(num),plane:val('plane'),scale:num('scale'),paint:num('paint'),opacity:num('opacity'),band:val('band'),tint:val('tint'),flip:$('flip').checked}}]));
  $('snap').onclick=()=>run(()=>edit([{op:'snap',id:selected,support:val('support'),hanging:$('hanging').checked,overlap:num('overlap'),root_band:num('root-band')}]));
  $('detach').onclick=()=>run(()=>edit([{op:'detach',id:selected}]));
  $('remove').onclick=()=>run(()=>edit([{op:'remove',id:selected}]));
  $('inspect').onclick=()=>run(()=>inspect(current().target));
  $('open').onclick=()=>run(()=>open(val('scenes')));$('new').onclick=()=>run(()=>open(val('name'),true));
  $('render').onclick=()=>run(async()=>{await render();$('preview').hidden=false;});
  $('depth').onchange=()=>{view?.setMode($('depth').checked);if(images)$('preview').src=$('depth').checked?images.depth:images.image;};
  $('flags').onchange=()=>view?.setShowUnsupported($('flags').checked);
  $('overlay').onchange=()=>view?.setShowOverlay($('overlay').checked);
  $('reset-view').onclick=()=>view?.resetCamera();
  if(view){
    view.onSelect=id=>select(id);
    view.onMove=(id,dx,dy)=>run(async()=>{const c=doc.cards.find(x=>x.id===id);if(!c)return;await edit([{op:'set',id,changes:{pos:[c.pos[0]+dx,c.pos[1]+dy,c.pos[2]]}}]);});
  }
  $('save').onclick=()=>run(async()=>{if(!doc)throw Error('No scene.');const name=val('name');const r=await api('save',{name,revision:name===loadedName?revision:null,document:doc});revision=r.revision;loadedName=name;modified(false);await list();status(`Saved ${r.path}`);});
  $('undo').onclick=()=>run(async()=>{if(!history.length)return;doc=history.pop();modified(true);refreshCards();await draw();});
  $('batch').onclick=()=>run(()=>edit(JSON.parse(val('operations'))));
  $('copy-draft').onclick=()=>run(async()=>{if(!doc)throw Error('No draft.');await navigator.clipboard.writeText(JSON.stringify(doc,null,2));status('Draft JSON copied.');});
  $('contract').onclick=()=>run(async()=>{$('contract-text').textContent=JSON.stringify(await api('help'),null,2);});
  function pick(e){
    if(!report)return '';const b=$('preview').getBoundingClientRect();const cv=$('pick');const x=Math.floor((e.clientX-b.left)/b.width*cv.width),y=Math.floor((e.clientY-b.top)/b.height*cv.height);
    if(x<0||y<0||x>=cv.width||y>=cv.height)return '';
    const p=cv.getContext('2d').getImageData(x,y,1,1).data,n=p[0]+256*p[1]+65536*p[2];return report.cards.find(c=>c.pick_id===n)?.id??'';
  }
  $('preview').addEventListener('pointerdown',e=>{if(busy)return;select(pick(e));if(!current()||(current().plane??'xy')!=='xy'||!report||report.camera.yaw!==0||report.camera.pitch!==0)return;drag={id:selected,start:[e.clientX,e.clientY],pos:[...current().pos]};$('preview').setPointerCapture(e.pointerId);e.preventDefault();});
  $('preview').addEventListener('pointerup',e=>{if(!drag)return;const d=drag;drag=null;const dx=e.clientX-d.start[0],dy=e.clientY-d.start[1];if(Math.hypot(dx,dy)<4)return;
    const camera=report.camera,h=$('preview').getBoundingClientRect().height;let world=camera.view_height/h;
    if(camera.projection==='perspective'){const distance=camera.view_height/(2*Math.tan(camera.fov*Math.PI/360));world*=(distance-d.pos[2])/distance;}
    run(()=>edit([{op:'set',id:d.id,changes:{pos:[d.pos[0]+dx*world,d.pos[1]-dy*world,d.pos[2]]}}]));
  });
  $('preview').addEventListener('pointercancel',()=>drag=null);
  window.addEventListener('beforeunload',e=>{if(dirty){e.preventDefault();e.returnValue='';}});
  // A scene link can also select a room for its collision overlay.
  run(async()=>{await list();$('selected-fields').hidden=true;
    const params=new URLSearchParams(location.search), named=params.get('scene'), room=params.get('room');
    const [world,id]=room?.split('/')||[];
    if(named){put('scenes',named);await open(named,false,room?{world,room:id}:null);}
    else if(room) await openRoom(world,id);
    else status('Open a scene or create a new draft.');});
})();
