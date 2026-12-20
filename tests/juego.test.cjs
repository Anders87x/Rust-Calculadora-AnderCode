const assert=require("node:assert/strict");
const test=require("node:test");
const {validateLevel,createGame,step,hurt,STEP}=require("../web/juego/app.js");
const level=validateLevel(require("../web/juego/level.json"));
const idle={left:false,right:false,jumpPressed:false};
const ticks=(g,n,input=idle)=>{for(let i=0;i<n;i++)step(g,input);};
test("nivel válido, dimensiones y entidades",()=>{
  assert.equal(level.id,1);assert.equal(level.crystals.length,25);
  assert.throws(()=>validateLevel({height:480}));
});
test("movimiento manual, salto, aterrizaje y carrera",()=>{
  const g=createGame(level);ticks(g,3);assert.equal(g.player.grounded,true);
  const x=g.player.x;ticks(g,30,{...idle,right:true});assert(g.player.x>x+65);
  const y=g.player.y;step(g,{...idle,jumpPressed:true});ticks(g,20);assert(g.player.y<y-55);
  ticks(g,100);assert.equal(g.player.grounded,true);assert.equal(g.player.y,362);
  const runner=createGame(level,"runner");ticks(runner,60);assert(runner.player.x>200);
});
test("cristales, colisión con púas, caída y reintento",()=>{
  const g=createGame(level);
  g.player.x=164;g.player.y=350;ticks(g,2);assert.equal(g.score,50);
  ticks(g,5);assert.equal(g.score,50);
  g.player.x=510;g.player.y=362;g.player.invincible=0;step(g,idle);assert.equal(g.lives,2);
  g.player.y=600;step(g,idle);assert.equal(g.lives,1);
  hurt(g,true);assert.equal(g.state,"lost");
});
test("pisar un dron, activar checkpoint y ganar",()=>{
  const g=createGame(level);
  const enemy=g.enemies[0];g.player.x=enemy.x;g.player.y=enemy.y-g.player.h-1;g.player.vy=300;
  step(g,idle);assert.equal(enemy.alive,false);assert(g.player.vy<0);assert.equal(g.score,100);
  g.player.x=level.checkpoint;g.player.y=362;g.player.vy=0;step(g,idle);assert.equal(g.checkpoint,true);
  hurt(g,true);assert.equal(g.player.x,level.checkpoint+12);
  g.player.x=level.finish;g.player.y=362;g.player.invincible=1;step(g,idle);assert.equal(g.state,"won");assert.equal(g.score,600);
});
test("los huecos del nivel caben en un salto y los checkpoints son seguros",()=>{
  const ground=level.platforms.filter(p=>p.y===402).sort((a,b)=>a.x-b.x);
  for(let i=1;i<ground.length;i++)assert(ground[i].x-ground[i-1].x-ground[i-1].w<150);
  for(const x of [level.spawn.x,level.checkpoint,level.finish])assert(ground.some(b=>b.x<=x&&x+32<b.x+b.w));
});
test("el nivel se puede completar sin perder energía en ambos modos",()=>{
  // Secuencias de saltos a intervalos de 8 ticks obtenidas de la simulación.
  const paths={
    classic:[20,32,44,68,79,91,114,130,142,152,169,186,198,214],
    runner:[20,33,53,74,86,109,123,135,145,160,176,187,203]
  };
  for(const [mode,jumps] of Object.entries(paths)){
    const g=createGame(level,mode),scheduled=new Set(jumps);
    for(let frame=0;frame<430&&g.state==="playing";frame++){
      for(let n=0;n<8;n++)step(g,{left:false,right:mode==="classic",jumpPressed:n===0&&scheduled.has(frame)});
    }
    assert.equal(g.state,"won",mode);assert.equal(g.lives,3,mode);
    assert(g.checkpoint,mode);assert(g.score>=500,mode);
  }
});
