(() => {
  "use strict";
  // Simulación determinista a 120 Hz, independiente de los fotogramas.
  const W=960,H=480,STEP=1/120,GRAVITY=1660,JUMP=650,MANUAL_SPEED=286,RUN_SPEED=302;
  const clamp=(n,min,max)=>Math.max(min,Math.min(max,n));
  const overlap=(a,b)=>a.x<b.x+b.w&&a.x+a.w>b.x&&a.y<b.y+b.h&&a.y+a.h>b.y;
  const pointRect=(p)=>({x:p.x-10,y:p.y-13,w:20,h:26});
  function validateLevel(l) {
    const finite=Number.isFinite;
    const point=p=>p&&finite(p.x)&&finite(p.y);
    if(!l||l.height!==H||!finite(l.width)||l.width<W||!point(l.spawn)||!finite(l.finish)||!finite(l.checkpoint)||
       !Array.isArray(l.platforms)||!Array.isArray(l.hazards)||!Array.isArray(l.crystals)||!Array.isArray(l.enemies)||
       !l.platforms.length||![...l.platforms,...l.hazards].every(p=>point(p)&&finite(p.w)&&finite(p.h)&&p.w>0&&p.h>0)||
       !l.crystals.every(point)||!l.enemies.every(e=>point(e)&&finite(e.min_x)&&finite(e.max_x))) throw new Error("Nivel inválido");
    return l;
  }
  function createGame(level,mode="classic"){
    return {level,mode,player:{x:level.spawn.x,y:level.spawn.y,w:32,h:40,vx:0,vy:0,grounded:false,facing:1,invincible:0,coyote:0,jumpBuffer:0},
      crystals:level.crystals.map(c=>({...c,collected:false})),enemies:level.enemies.map((e,i)=>({...e,w:32,h:30,dir:i%2?-1:1,alive:true})),
      score:0,lives:3,checkpoint:false,state:"playing",time:0,camera:0,notice:"",noticeTime:0};
  }
  function respawn(g){
    const p=g.player;
    p.x=g.checkpoint?g.level.checkpoint+12:g.level.spawn.x;p.y=g.level.spawn.y;
    p.vx=0;p.vy=0;p.grounded=false;p.coyote=0;p.jumpBuffer=0;p.invincible=1.25;
    g.camera=clamp(p.x-230,0,g.level.width-W);
  }
  function hurt(g,fall=false){
    if(g.state!=="playing"||(!fall&&g.player.invincible>0))return;
    g.lives--;
    if(g.lives<=0){g.state="lost";g.notice="";return;}
    respawn(g);g.notice=g.checkpoint?"Regreso al punto de control":"Energía perdida · vuelve a intentarlo";g.noticeTime=2;
  }
  function step(g,input,dt=STEP){
    if(g.state!=="playing")return;
    const p=g.player,L=g.level;
    g.time+=dt;p.invincible=Math.max(0,p.invincible-dt);g.noticeTime=Math.max(0,g.noticeTime-dt);
    p.coyote=p.grounded?0.10:Math.max(0,p.coyote-dt);
    if(input.jumpPressed)p.jumpBuffer=0.13;else p.jumpBuffer=Math.max(0,p.jumpBuffer-dt);
    if(p.jumpBuffer>0&&p.coyote>0){p.vy=-JUMP;p.grounded=false;p.coyote=0;p.jumpBuffer=0;}
    const direction=g.mode==="runner"?1:Number(input.right)-Number(input.left);
    p.vx=direction*(g.mode==="runner"?RUN_SPEED:MANUAL_SPEED);
    if(direction)p.facing=direction;
    p.x+=p.vx*dt;
    for(const b of L.platforms){
      if(overlap(p,b)){if(p.vx>0)p.x=b.x-p.w;else if(p.vx<0)p.x=b.x+b.w;p.vx=0;}
    }
    p.x=clamp(p.x,0,L.width-p.w);
    const oldBottom=p.y+p.h;
    p.vy=Math.min(p.vy+GRAVITY*dt,950);p.y+=p.vy*dt;p.grounded=false;
    for(const b of L.platforms){
      if(overlap(p,b)){
        if(p.vy>=0){p.y=b.y-p.h;p.grounded=true;}else p.y=b.y+b.h;
        p.vy=0;
      }
    }
    if(p.y>L.height+60){hurt(g,true);return;}
    for(const e of g.enemies){
      if(!e.alive)continue;
      e.x+=e.dir*72*dt;
      if(e.x>e.max_x){e.x=e.max_x;e.dir=-1;}else if(e.x<e.min_x){e.x=e.min_x;e.dir=1;}
      if(overlap(p,e)){
        if(p.vy>0&&oldBottom<=e.y+9){e.alive=false;p.y=e.y-p.h;p.vy=-370;g.score+=100;}
        else if(p.invincible<=0){hurt(g);return;}
      }
    }
    if(p.invincible<=0&&L.hazards.some(b=>overlap(p,{x:b.x+5,y:b.y+6,w:b.w-10,h:b.h-6}))){hurt(g);return;}
    for(const c of g.crystals)if(!c.collected&&overlap(p,pointRect(c))){c.collected=true;g.score+=50;}
    if(!g.checkpoint&&p.x+p.w/2>=L.checkpoint&&p.grounded){
      g.checkpoint=true;g.notice="Punto de control activado";g.noticeTime=2.4;
    }
    if(p.x+p.w/2>=L.finish&&p.grounded){g.score+=500;g.state="won";return;}
    const target=clamp(p.x-240,0,L.width-W);
    g.camera+=(target-g.camera)*Math.min(1,dt*8);
  }

  // Exportación para pruebas Node; en el navegador la simulación es local.
  if(typeof module!=="undefined"&&module.exports){module.exports={validateLevel,createGame,step,hurt,STEP};return;}
  const $=id=>document.getElementById(id);
  const canvas=$("game"),ctx=canvas.getContext("2d");
  if(!ctx){$("overlay-title").textContent="Canvas no disponible";$("overlay-text").textContent="Prueba otro navegador compatible.";return;}
  const overlay=$("overlay"),action=$("overlay-action"),mode=$("mode"),pause=$("pause"),restart=$("restart");
  let level=null,game=null,view="loading",previous=0,accumulator=0,jumpPressed=false,loadToken=0;
  const keyboard=new Set(),pointerMap=new Map();
  const inputActive=id=>keyboard.has(id)||[...pointerMap.values()].includes(id);
  function clearInput(){
    keyboard.clear();pointerMap.clear();jumpPressed=false;
    document.querySelectorAll(".touch-key").forEach(el=>el.classList.remove("active"));
  }
  function readBest(){
    try{const n=Number(localStorage.getItem("andercode.chispa.best."+mode.value));return Number.isFinite(n)&&n>=0?n:0;}catch{return 0;}
  }
  function storeBest(){
    if(!game)return;
    try{const key="andercode.chispa.best."+game.mode;const best=Number(localStorage.getItem(key))||0;if(game.score>best)localStorage.setItem(key,String(game.score));}catch{}
    $("best").textContent=readBest();
  }
  function showOverlay(kicker,title,text,button,enabled=true){
    $("overlay-kicker").textContent=kicker;$("overlay-title").textContent=title;$("overlay-text").textContent=text;
    action.textContent=button;action.disabled=!enabled;overlay.hidden=false;
  }
  function updateHud(){
    if(!game)return;
    const count=game.crystals.filter(c=>c.collected).length;
    $("crystals").textContent=count+" / "+game.crystals.length;$("lives").textContent=game.lives+" / 3";
    $("score").textContent=String(game.score).padStart(4,"0");
    const progress=game.state==="won"?100:Math.min(99,Math.floor((game.player.x/game.level.finish)*100));
    $("progress").value=progress;$("progress-label").textContent=progress+"%";
  }
  function configureReady(){
    game=createGame(level,mode.value);view="ready";clearInput();updateHud();$("best").textContent=readBest();
    pause.disabled=true;restart.disabled=true;mode.disabled=false;pause.textContent="Pausar";
    showOverlay("NIVEL 01","Ruta del Cobre",mode.value==="runner"?"Chispa corre sola. Salta en el momento adecuado y llega a la baliza.":"Explora el desierto y reúne cristales. Usa las flechas para moverte y Espacio para saltar.","Jugar");
    draw();
  }
  async function load(){
    const token=++loadToken;view="loading";level=null;game=null;mode.disabled=true;pause.disabled=true;restart.disabled=true;
    showOverlay("NIVEL 01","Preparando el viaje","Cargando el escenario desde nuestro servidor Rust…","Cargando…",false);
    try{
      const response=await fetch("/api/juego/nivel",{signal:AbortSignal.timeout(10000)});
      if(!response.ok)throw new Error("HTTP "+response.status);
      const data=validateLevel(await response.json());if(token!==loadToken)return;
      level=data;configureReady();console.info("[Chispa] Nivel cargado:",data.name);
    }catch(error){
      if(token!==loadToken)return;
      view="error";showOverlay("CONEXIÓN","No se pudo cargar el nivel","Comprueba que el servidor AnderCode está iniciado.","Reintentar");
      console.error("[Chispa] Error al cargar nivel",error);
    }
  }
  function start(){
    if(!level)return;game=createGame(level,mode.value);view="playing";resetClock();clearInput();
    mode.disabled=true;pause.disabled=false;restart.disabled=false;pause.textContent="Pausar";overlay.hidden=true;
    updateHud();canvas.focus({preventScroll:true});console.info("[Chispa] Partida iniciada:",game.mode);
  }
  function resetClock(){previous=0;accumulator=0;}
  function setPaused(value){
    if(view!=="playing"&&view!=="paused")return;
    clearInput();resetClock();
    if(value){view="paused";pause.textContent="Continuar";showOverlay("PAUSA","Tómate un respiro","La partida está detenida.","Continuar");}
    else{view="playing";pause.textContent="Pausar";overlay.hidden=true;canvas.focus({preventScroll:true});}
  }
  function finish(){
    view=game.state;clearInput();storeBest();mode.disabled=false;pause.disabled=true;
    const count=game.crystals.filter(c=>c.collected).length;
    if(view==="won")showOverlay("MISIÓN COMPLETADA","¡Baliza activada!","Puntos: "+game.score+" · Cristales: "+count+"/"+game.crystals.length+" · "+Math.round(game.time)+" s","Volver a jugar");
    else showOverlay("FIN DEL VIAJE","Sin energía","Puntos: "+game.score+" · Cristales: "+count+"/"+game.crystals.length,"Reintentar");
    console.info("[Chispa] Partida terminada:",view,game.score);
  }
  action.addEventListener("click",()=>{if(view==="error")load();else if(view==="paused")setPaused(false);else if(level)start();});
  restart.addEventListener("click",start);pause.addEventListener("click",()=>setPaused(view==="playing"));
  mode.addEventListener("change",()=>{if(level&&view!=="playing"&&view!=="paused")configureReady();});
  const keyMap={ArrowLeft:"left",KeyA:"left",ArrowRight:"right",KeyD:"right",Space:"jump",ArrowUp:"jump",KeyW:"jump"};
  window.addEventListener("keydown",e=>{
    if(e.target instanceof HTMLSelectElement||e.target instanceof HTMLInputElement||e.target instanceof HTMLTextAreaElement||e.target instanceof HTMLButtonElement)return;
    const input=keyMap[e.code];
    if(input&&view==="playing"){
      e.preventDefault();if(input==="jump"&&!keyboard.has(input))jumpPressed=true;keyboard.add(input);
    }else if(e.code==="KeyP"||e.code==="Escape"){
      if(view==="playing"||view==="paused"){e.preventDefault();if(!e.repeat)setPaused(view==="playing");}
    }else if(e.code==="KeyR"&&level&&!e.repeat){e.preventDefault();start();}
  });
  window.addEventListener("keyup",e=>{const input=keyMap[e.code];if(input)keyboard.delete(input);});
  document.querySelectorAll("[data-input]").forEach(button=>{
    button.addEventListener("pointerdown",e=>{
      e.preventDefault();if(view!=="playing")return;
      const input=button.dataset.input;
      if(input==="jump"&&!inputActive("jump"))jumpPressed=true;
      pointerMap.set(e.pointerId,input);button.setPointerCapture(e.pointerId);button.classList.add("active");
    });
    function release(e){pointerMap.delete(e.pointerId);if(!inputActive(button.dataset.input))button.classList.remove("active");}
    for(const event of ["pointerup","pointercancel","lostpointercapture"])button.addEventListener(event,release);
  });
  window.addEventListener("blur",()=>{clearInput();if(view==="playing")setPaused(true);});
  document.addEventListener("visibilitychange",()=>{if(document.hidden&&view==="playing")setPaused(true);});

  // Ilustraciones originales dibujadas con rectángulos y polígonos de Canvas.
  const rect=(x,y,w,h,color)=>{ctx.fillStyle=color;ctx.fillRect(Math.round(x),Math.round(y),w,h);};
  function polygon(points,color){ctx.fillStyle=color;ctx.beginPath();points.forEach(([x,y],i)=>i?ctx.lineTo(x,y):ctx.moveTo(x,y));ctx.closePath();ctx.fill();}
  function backdrop(camera,t){
    const sky=ctx.createLinearGradient(0,0,0,H);sky.addColorStop(0,"#25213b");sky.addColorStop(.60,"#9c6468");sky.addColorStop(1,"#e2a476");ctx.fillStyle=sky;ctx.fillRect(0,0,W,H);
    ctx.fillStyle="#f8c783";ctx.beginPath();ctx.arc(765-camera*.045,124,58,0,Math.PI*2);ctx.fill();
    for(let i=0;i<17;i++){const x=((i*193+70-camera*.08)%1100+1100)%1100-30;rect(x,20+(i*31)%145,2,2,"#f9d6aa88");}
    for(let i=-1;i<7;i++){
      let x=i*250-(camera*.15%250);polygon([[x-60,340],[x+36,196],[x+114,258],[x+170,188],[x+278,340]],"#514959");
      polygon([[x+30,340],[x+155,241],[x+290,340]],"#63515d");
    }
    for(let i=-1;i<6;i++){
      let x=i*340-camera*.31%340;polygon([[x-30,425],[x+44,306],[x+80,306],[x+122,268],[x+191,268],[x+230,320],[x+323,420]],"#704c56");
      rect(x+122,268,69,8,"#8b5f62");rect(x+44,306,36,5,"#8b5f62");
    }
    rect(0,384,W,96,"#503948");
    for(let i=-1;i<12;i++){let x=i*98-camera*.5%98;rect(x,390+(i%3)*4,35,3,"#a26b5c");}
  }
  const visible=(x,w,cam)=>x+w>=cam-20&&x<=cam+W+20;
  function platform(b,cam){
    if(!visible(b.x,b.w,cam))return;
    const x=Math.round(b.x-cam),y=b.y;
    rect(x,y,b.w,b.h,b.h>20?"#845044":"#a5624e");rect(x,y,b.w,5,"#f3bc76");rect(x,y+5,b.w,4,"#c58655");
    for(let j=0;j<b.w;j+=24){rect(x+j,y+12,Math.min(10,b.w-j),4,"#694441");if(b.h>28)rect(x+j+Math.min(7,b.w-j),y+29,Math.min(12,Math.max(0,b.w-j-7)),5,"#9c6352");}
    if(b.h>25)rect(x,y+b.h-6,b.w,6,"#68433e");
  }
  function crystal(c,cam,t){
    const x=c.x-cam,y=c.y+Math.sin(t*4+c.x*.02)*3;
    polygon([[x,y-12],[x+9,y-3],[x+7,y+7],[x,y+13],[x-7,y+7],[x-9,y-3]],"#5bc9ca");
    polygon([[x,y-12],[x+9,y-3],[x,y+6],[x-6,y-2]],"#a7ffdc");rect(x-2,y-4,3,7,"#ecffe3");
  }
  function spikes(b,cam){
    const x=b.x-cam;rect(x,b.y+b.h-5,b.w,5,"#793c40");
    for(let k=0;k<Math.ceil(b.w/14);k++){let left=x+k*14,right=Math.min(x+b.w,left+14);polygon([[left,b.y+b.h-5],[(left+right)/2,b.y],[right,b.y+b.h-5]],"#ed8c74");}
  }
  function drone(e,cam,t){
    const x=Math.round(e.x-cam),y=e.y+Math.sin(t*6+e.x)*1.5;
    rect(x+3,y+12,26,14,"#642e46");rect(x,y+9,32,13,"#ab5762");rect(x+5,y+4,22,19,"#df8d78");rect(x+9,y+8,14,8,"#3a2a45");
    rect(x+13+(e.dir>0?4:0),y+10,4,4,"#ffebac");rect(x+3,y+25,8,5,"#462e3c");rect(x+21,y+25,8,5,"#462e3c");
  }
  function tower(x,cam,isFinish,active){
    x-=cam;
    rect(x+8,316,10,86,"#3e3d4b");rect(x,398,26,4,"#e5b378");rect(x-5,309,36,20,"#242c3c");rect(x-1,312,28,13,active?"#83f2cd":isFinish?"#ffb477":"#9ca3a8");
    if(active||isFinish){ctx.globalAlpha=.18;rect(x+7,274,12,36,active?"#8df6cb":"#ffc187");ctx.globalAlpha=1;}
    if(isFinish){ctx.font="bold 12px monospace";ctx.fillStyle="#fff0c7";ctx.textAlign="center";ctx.fillText("BALIZA",x+13,299);}
  }
  function robot(p,cam,t){
    if(p.invincible>0&&Math.floor(t*12)%2)return;
    let x=Math.round(p.x-cam),y=Math.round(p.y);
    ctx.save();if(p.facing<0){ctx.translate(x+p.w,y);ctx.scale(-1,1);x=0;y=0;}else{ctx.translate(x,y);x=0;y=0;}
    const gait=p.grounded&&p.vx?Math.floor(t*14)%2:0;
    rect(15,0,3,6,"#603d39");rect(13,0,7,3,"#ffda87");rect(4,6,24,19,"#a85c40");
    rect(2,8,28,15,"#f2aa61");rect(6,9,21,10,"#323a4c");rect(13,11,10,6,"#7de9d0");rect(21,12,3,3,"#eaffd6");
    rect(6,24,20,11,"#cc7849");rect(10,25,12,8,"#ffcc85");rect(15,27,4,4,"#44515a");
    rect(1,25,5,8,"#f4af68");rect(26,25,5,8,"#efa35f");
    rect(7,34-gait*2,8,6,"#343e4c");rect(18,34-(1-gait)*2,8,6,"#343e4c");rect(6,38-gait*2,10,2,"#a2c3bf");rect(17,38-(1-gait)*2,10,2,"#a2c3bf");ctx.restore();
  }
  function draw(){
    const cam=game?.camera??0,t=game?.time??0;ctx.imageSmoothingEnabled=false;backdrop(cam,t);
    if(!game)return;
    for(const b of game.level.platforms)platform(b,cam);
    for(const b of game.level.hazards)if(visible(b.x,b.w,cam))spikes(b,cam);
    for(const c of game.crystals)if(!c.collected&&visible(c.x,20,cam))crystal(c,cam,t);
    for(const e of game.enemies)if(e.alive&&visible(e.x,e.w,cam))drone(e,cam,t);
    tower(game.level.checkpoint,cam,false,game.checkpoint);tower(game.level.finish,cam,true,game.state==="won");
    robot(game.player,cam,t);
    if(game.noticeTime>0){rect(W/2-190,17,380,34,"#1b2732e8");ctx.fillStyle="#fff0ce";ctx.textAlign="center";ctx.font="bold 14px system-ui";ctx.fillText(game.notice,W/2,39);}
  }
  function frame(now){
    if(!previous)previous=now;
    if(view==="playing"&&game){
      accumulator+=Math.min((now-previous)/1000,.1);
      while(accumulator>=STEP&&game.state==="playing"){
        step(game,{left:inputActive("left"),right:inputActive("right"),jumpPressed},STEP);jumpPressed=false;accumulator-=STEP;
      }
      updateHud();if(game.state!=="playing")finish();
    }
    previous=now;draw();requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);load();
})();
