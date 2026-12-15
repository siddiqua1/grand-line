const $=s=>document.querySelector(s), app=$('#app'), detail=$('#detail')
const icons={
 compass:'M12 2 22 20 12 16 2 20Z M12 2v14',
 Fleet:'M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z',
 Focus:'M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6 M8 12a4 4 0 1 0 8 0 4 4 0 1 0-8 0',
 Inbox:'M2 14 6 4h12l4 10v6H2z M2 14h6l2 3h4l2-3h6',
 node:'M3 4h18v6H3z M3 14h18v6H3z M6 7h1m-1 10h1',
 gauge:'M3 18a10 10 0 1 1 18 0H3z M12 15l5-7',
 bot:'M3 7h18v13H3z M12 7V3h-2 M8 12v2m8-2v2',
 pause:'M8 5v14M16 5v14',play:'M6 4v16l14-8z',
 pulse:'M1 12h6l3-8 4 16 3-8h6',
 Atlas:'M2 19 10 4l8 15z M14 11l3-5 6 13h-5',
 Relay:'M2 8h18l-5-5 M22 16H4l5 5',
 Prism:'M12 2 22 8v9l-10 5-10-5V8z M2 8l10 5 10-5 M12 13v9',
 Cove:'M2 9q5-6 10 0t10 0 M2 16q5-6 10 0t10 0',
 arrow:'M5 12h14m-6-6 6 6-6 6',back:'M19 12H5m6-6-6 6 6 6', close:'M6 6l12 12M6 18 18 6',
 graph:'M2 9h6v6H2z M16 3h6v6h-6z M16 15h6v6h-6z M8 12h4V6h4m-4 6v6h4',
 board:'M3 4h7v16H3z M14 4h7v10h-7z',check:'M4 12l5 5L20 6'
}
const icon=k=>`<svg aria-hidden="true" viewBox="0 0 24 24"><path d="${icons[k]}"/></svg>`
const btn=(a,t,c='')=>`<button data-do="${a}" class="${c}">${t}</button>`
const projects=[
 ['Atlas','Offline maps','Keep saved routes searchable without a network connection.','48m','6s','Indexed 18,204 trail segments','Matched 96% of offline queries','Measured a 42 MB index','Choose a search index','Compact trie','Full text','Saves 17 MB on older devices.','Improves fuzzy matching by 3%.','Blocks the Android package.',212,47,2],
 ['Relay','Event delivery','Deliver every queued event once after a reconnect.','2m','3s','Replayed 6,000 events','Removed duplicate acknowledgments','Passed 84 transport tests','Set retry window','30 seconds','2 minutes','Recovers brief drops quickly.','Handles long tunnels at higher memory cost.','Load tests can continue independently.',386,101,3],
 ['Prism','Color engine','Preserve color contrast across exported themes.','5m','9s','Parsed 32 theme files','Checked 128 color pairs','Captured dark mode snapshots','Select preview prototype','Split view','Overlay','Keeps both palettes visible.','Provides more room for individual tokens.','Delays the preview review.',144,23,2],
 ['Cove','Archive sync','Restore encrypted snapshots across two devices.','12m','Unknown','Verified archive checksums','Restored 4,210 records','Compared both device manifests',null,null,null,null,null,null,62,18,4]
].map(([name,area,goal,time,beat,...x],i)=>({name,area,goal,time,beat,evidence:x.slice(0,3),question:x[3],options:x.slice(4,6),why:x.slice(6,8),cost:x[8],add:x[9],del:x[10],step:x[11],i,logs:[],paused:false}))
const names=['Fleet','Focus','Inbox'], keys='ABC'
const settings=window.grandLine||{}, start={focus:'B',review:'C'}[settings.layout]||'A'
let collapsed=false
let v=Math.max(0,keys.indexOf(new URLSearchParams(location.search).get('variant')||start)), id=0, graph=v===1, reserve=settings.provider_reserves?.codex??18, paused=false, timer
const current=()=>projects[id], pending=p=>p.question&&!p.answer, queue=()=>projects.filter(pending)
const status=p=>paused||p.paused?'Paused':p.i===0&&pending(p)?'Stalled':p.i===3?'Verifying':'Running'
const badge=p=>`<span class="badge ${status(p)}">${status(p)}</span>`
const mark=p=>`<span class="mark m${p.i}">${icon(p.name)}</span>`
const label=p=>`${mark(p)}<span><b>${p.name}</b><small>${p.area}</small></span>`
const heading=(title,right='')=>`<div class="row"><h2>${title}</h2>${right}</div>`
const steps=['Plan','Build','Evaluate','Integrate','Verify']
function spark(p){
 const points=['0,24 9,18 16,20 23,7 28,14 38,14 43,20 110,20','0,25 9,18 16,20 26,9 34,21 43,15 49,19 59,5 66,16 72,13 78,19 89,8 99,11 110,3','0,22 9,22 16,13 25,17 33,6 42,19 52,22 59,11 68,17 75,8 88,15 95,6 110,12','0,25 12,24 20,14 30,16 37,9 46,17 57,14 68,8 80,15 91,9 110,9'][p.answer&&p.i===0?1:p.i]
 return `<svg class="spark ${status(p)}" viewBox="0 0 110 30"><defs><linearGradient id="g${id}-${p.i}" x2="0" y2="1"><stop stop-color="currentColor" stop-opacity=".28"/><stop offset="1" stop-color="currentColor" stop-opacity="0"/></linearGradient></defs><polygon points="0,30 ${points} 110,30" fill="url(#g${id}-${p.i})"/><polyline points="${points}" fill="none" stroke="currentColor" stroke-width="1.6"/></svg>`
}
function fleet(){
 return `<section class="fleet">${heading('Projects','<small>Last hour · simulated</small>')}<div class="table head"><span>Project</span><span>State</span><span>Progress</span><span>Heartbeat</span><span>Activity</span></div>${projects.map(p=>btn('project:'+p.i,`<span class="identity">${label(p)}</span>${badge(p)}<span class="mono ${status(p)}">${p.time} ago</span><span class="mono">${p.beat}</span>${spark(p)}`,'table '+(p.i===id?'selected':''))).join('')}</section>`
}
function hud(p){
 return `<section>${heading(mark(p)+p.name+' <em>/ HUD</em>',btn('pause',icon(p.paused?'play':'pause')+(p.paused?'Resume':'Pause'),'soft'))}
 <p class="goal">${p.goal}</p><div class="row meta"><span>Progress <b>${p.time} ago</b></span><span>Heartbeat <b>${p.beat}</b></span>${badge(p)}</div>
 <div class="steps">${steps.map((s,i)=>`<span class="${i<p.step?'done':i===p.step?'now':''}">${s}</span>`).join('')}</div>
 ${heading('Evidence',`<code>+${p.add} <i>−${p.del}</i></code>`)}
 ${p.evidence.map((e,i)=>btn('proof:'+i,icon('check')+e+'<em>↗</em>','proof')).join('')}
 ${pending(p)?btn('review:'+id,icon('Inbox')+p.question+icon('arrow'),'call'): `<p class="ok">${p.answer?'Selected · '+p.answer:'Restore verification in progress'}</p>`}</section>`
}
const agents=['Mira','Sol','Ivo','Nia']
function board(p){
 const tasks=[p.evidence[0],p.evidence[1],p.answer||p.question||'Compare devices','Verify integrated build']
 const state=i=>i<2||i===2&&p.answer?'Done':paused||p.paused?'Paused':i===2&&pending(p)?'Decision':i===3&&pending(p)?'Waiting':'Active'
 const nodes=tasks.map((t,i)=>btn('agent:'+i,`<small class="${state(i)}">0${i+1} · ${state(i)}</small><b>${t}</b><span><strong>${agents[i][0]}</strong>${agents[i]}</span>`,'task n'+i))
 return `<section class="work">${heading('Swarm',`<div class="tabs">${btn('board',icon('board')+'Board',!graph?'active':'')}${btn('graph',icon('graph')+'Graph',graph?'active':'')}</div>`)}
 ${graph?`<div class="canvas"><div class="graph"><svg viewBox="0 0 600 250" preserveAspectRatio="none"><path d="M150 61H185Q200 61 200 81V105Q200 125 220 125H460M150 189H185Q200 189 200 169V145Q200 125 220 125M208 119l7 6-7 6m200-12 7 6-7 6"/></svg>${nodes.join('')}</div></div>`:`<div class="board">${['Complete',pending(p)?'Needs you':p.answer?'Resolved':'In flight',pending(p)?'Queued':'In flight'].map((s,i)=>`<div><small>${s}</small>${i?nodes[i+1]:nodes[0]+nodes[1]}</div>`).join('')}</div>`}
 <small>Select a task to inspect its owner and dependencies.</small></section>`
}
function resources(){
 return `<section class="resources">${heading(icon('gauge')+'Usage',btn('usage','Adjust','link'))}<div class="row"><b>Codex · 5h</b><code>54% used</code></div><div class="meter"><div style="width:54%"></div><i style="width:${Math.min(reserve,46)}%"></i></div><div class="row"><small>${Math.max(0,46-reserve)}% available</small><small class="Decision">${reserve}% reserved</small></div><hr>
 ${heading(icon('node')+'Machines','<small>2 online</small>')}${['Kepler','Vega'].map((m,i)=>btn('machine:'+i,`<span class="dot"></span>${m}<small>${i?'Worker':'Leader'}</small><code>${i?62:31}% CPU</code>`,'machine')).join('')}</section>`
}
function coordinator(p){
 return `<section>${heading(icon('bot')+'Coordinator','<small>'+p.name+'</small>')}<p>${summary(p)}</p>${p.logs.map(l=>'<p class="log">'+l+'</p>').join('')}<form class="chat"><input required aria-label="Coordinator message" placeholder="Ask about progress or blockers…" maxlength="180"><button aria-label="Send">${icon('arrow')}</button></form></section>`
}
function summary(p){return paused||p.paused?'Dispatch paused. Existing evidence is preserved.':p.answer?'Decision recorded · '+p.answer+'. Integration can proceed.':p.i===0?'Heartbeat is healthy, but progress stalled 48 minutes ago. Mira is waiting on your index choice.':p.evidence[2]+'. '+(pending(p)?p.cost:'Final verification is running.')}
function VariantA(p){return `<div class="layout"><div>${fleet()}${board(p)}</div><div>${hud(p)}${resources()}${coordinator(p)}</div></div>`}
function VariantB(p){return `<div class="focus ${collapsed?"compact":""}"><aside>${btn("sidebar",icon(collapsed?"arrow":"back")+"<span class="+(collapsed?"sr":"caption")+">"+(collapsed?"Expand":"Collapse")+" projects</span>","soft")}${projects.map(q=>btn('project:'+q.i,label(q),'identity '+(id===q.i?'selected':''))).join('')}</aside><div>${board(p)}${coordinator(p)}</div><div>${hud(p)}${resources()}</div></div>`}
function decision(p){
 return `<section><small class="Decision">${p.name} / REV 04 · ${p.i?'Direction':'Blocking'}</small><h1>${p.question}</h1><p>${p.goal}</p><p><b>Dependency</b> · ${p.cost}</p>${p.options.map((o,i)=>btn('choose:'+i,`<b>${o}${i?'':' · Recommended'}</b><span>${p.why[i]}</span>${icon('arrow')}`,'option')).join('')}</section>`
}
function VariantC(p){
 return `<div class="inbox"><div><section>${heading('Decisions','<code>'+queue().length+' open</code>')}${queue().map(q=>btn('project:'+q.i,`<small>${q.i?'Direction':'Blocking'} · ${q.name}</small><b>${q.question}</b>`,'item '+(q===p?'selected':''))).join('')||'<p>All decisions resolved.</p>'}</section>${resources()}</div><div>${pending(p)?decision(p):'<section><h2>Queue cleared</h2></section>'}${coordinator(p)}${board(p)}</div>${hud(p)}</div>`
}
function render(){
 const p=current()
 app.innerHTML=`<header><div class="brand">${icon('compass')}Grand Line</div><nav>${names.map((n,i)=>btn('view:'+i,icon(n)+n+(i===2?' <sup>'+queue().length+'</sup>':''),v===i?'active':'')).join('')}</nav><small class="sim">Simulated</small>${btn('global',icon(paused?'play':'pause')+(paused?'Resume all':'Pause all'),'soft')}</header>
 <main><div class="row title"><h1>${['Fleet overview',p.name+' / Focus','Decision inbox'][v]}</h1>${btn('ask',icon('bot')+'Coordinator','primary')}</div>${[VariantA,VariantB,VariantC][v](p)}</main>
 <footer>${btn('prev',icon('back')+'<span class="sr">Previous layout</span>')}<b>${keys[v]} · ${names[v]}</b>${btn('next',icon('arrow')+'<span class="sr">Next layout</span>')}</footer>`
}
function switchTo(n){
 v=(n+3)%3; graph=v===1
 if(v===2&&!pending(current())&&queue().length)id=queue()[0].i
 const url=new URL(location.href); url.searchParams.set('variant',keys[v])
 try{history.replaceState(null,'',url)}catch{location.href=url;return}
 render();scrollTo(0,0)
}
function modal(html){
 detail.innerHTML=btn('close',icon('close')+'<span class="sr">Close</span>','close')+html
 detail.showModal()
}
function notify(t){clearTimeout(timer);$('#notice').textContent=t;timer=setTimeout(()=>$('#notice').textContent='',3200)}
document.onclick=e=>{
 const b=e.target.closest('[data-do]');if(!b)return
 const [a,k]=b.dataset.do.split(':'),i=Number(k),p=current()
 switch(a){
 case 'close':return detail.close()
 case 'view':return switchTo(i)
 case 'sidebar':collapsed=!collapsed;break
 case 'prev':return switchTo(v-1)
 case 'next':return switchTo(v+1)
 case 'project': id=i;break
 case 'review':id=i;return switchTo(2)
 case 'choose':
 if(!pending(p))return
 p.answer=p.options[i];p.step=3;p.logs.push('Approved · '+p.answer);notify(p.name+' · '+p.answer+' selected')
 if(queue().length)id=queue()[0].i
 scrollTo(0,0);break
 case 'global':paused=!paused;notify(paused?'Fleet dispatch paused':'Fleet dispatch resumed');break
 case 'pause':p.paused=!p.paused;break
 case 'graph':case 'board':graph=a==='graph';break
 case 'ask':modal(coordinator(p));return detail.querySelector('input').focus()
 case 'proof':return modal(`<section><small>${p.name} / EVIDENCE 0${i+1}</small><h2>${p.evidence[i]}</h2><code>${['build','test','report'][i]}/${p.name.toLowerCase()}-${i+1}.log</code><p>${['Source snapshot verified against the pinned fixture.','Repeat run matched the reference output.','Results attached to revision 04 for review.'][i]}</p><p>Owner · ${agents[i]} / ${i%2?'Vega':'Kepler'}</p></section>`)
 case 'agent':return modal(`<section><small>${p.name} / AGENT 0${i+1}</small><h2>${agents[i]} · ${['Builder','Evaluator','Architect','Integrator'][i]}</h2><p>${b.querySelector('b').textContent}</p><p>Depends on · ${['No dependencies','No dependencies','01 + 02','03'][i]}</p><code>${i%2?'Vega':'Kepler'} / Codex · ${b.querySelector('small').textContent}</code><p>${summary(p)}</p>${i<2?btn('proof:'+i,'Open evidence','primary'):pending(p)?btn('route','Review decision','primary'):''}</section>`)
 case 'route':detail.close();return switchTo(2)
 case 'usage':return modal(`<section><h2>Usage reservation</h2><p>Protect shared Codex capacity for interactive work across both machines. Reported usage is 54%. Resets in 1h 42m.</p><form id="quota"><label>Reserve <output>${reserve}%</output><input type="range" min="0" max="100" value="${reserve}"></label><button class="primary">Apply reservation</button></form><p>Metered fallback disabled.</p></section>`)
 case 'machine':return modal(`<section><h2>${i?'Vega · Worker':'Kepler · Leader'}</h2><p>Online · ${i?'14':'1'} ms latency</p><code>${i?'62% CPU · 21/32 GB RAM · 7/12 GB GPU':'31% CPU · 24/64 GB RAM · GPU unknown'}</code><p>${i?146:322} GB disk free · CLI authentication, repository permissions and isolation checks passed.</p></section>`)
 }
 render()
 if(a==='project'&&innerWidth<1000)document.querySelector(v===0?'.layout>div+div>section':v===1?'.work':'.inbox>div+div>section').scrollIntoView()
}
document.oninput=e=>{if(e.target.type==='range')$('output').textContent=e.target.value+'%'}
document.onsubmit=e=>{
 e.preventDefault()
 const f=e.target,input=f.querySelector('input'),p=current()
 if(f.id==='quota'){reserve=Number(input.value);detail.close();notify('Reserved '+reserve+'%');render();return}
 const q=input.value.trim();if(!q)return
 const safe=q.replaceAll('&','&amp;').replaceAll('<','&lt;')
 p.logs.push('You · '+safe,/usage|quota|reserve/i.test(q)?reserve+'% reserved. '+(Math.max(0,46-reserve))+'% available.':/goal/i.test(q)?p.goal:/evidence|progress/i.test(q)?p.evidence.join(' · '):summary(p))
 render();if(detail.open){modal(coordinator(p));detail.querySelector('input').focus()}
}
document.onkeydown=e=>{
 if(detail.open||e.altKey||e.ctrlKey||e.metaKey||e.target.closest('input,textarea,select,[contenteditable]'))return
 if(['ArrowLeft','ArrowRight'].includes(e.key)){e.preventDefault();switchTo(v+(e.key==='ArrowRight'?1:-1))}
}
render()
