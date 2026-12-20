//! Renderizado nativo del desierto de Chispa con el Painter de egui.
//! Las figuras originales del juego web se dibujan con primitivas vectoriales;
//! no hay WebView, imágenes remotas ni dependencias de JavaScript.

use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};
use crate::game::engine::{Bounds, Crystal, Enemy, Game, Player, State, VIEW_H, VIEW_W};

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

struct Canvas<'a> {
    painter: &'a Painter,
    rect: Rect,
    scale: f32,
}

impl Canvas<'_> {
    fn pos(&self, x: f64, y: f64) -> Pos2 {
        self.rect.min + egui::vec2(x as f32 * self.scale, y as f32 * self.scale)
    }

    fn rect(&self, x: f64, y: f64, w: f64, h: f64, color: u32) {
        self.painter.rect_filled(Rect::from_min_max(self.pos(x, y), self.pos(x+w, y+h)), 0u8, rgb(color));
    }

    fn circle(&self, x: f64, y: f64, radius: f64, color: u32) {
        self.painter.circle_filled(self.pos(x, y), radius as f32 * self.scale, rgb(color));
    }

    fn poly(&self, points: &[(f64, f64)], color: u32) {
        self.painter.add(Shape::convex_polygon(
            points.iter().map(|&(x,y)| self.pos(x,y)).collect(), rgb(color), Stroke::NONE,
        ));
    }

    fn text(&self, x: f64, y: f64, size: f32, text: &str, color: u32) {
        self.painter.text(self.pos(x,y), Align2::CENTER_CENTER, text,
            FontId::proportional((size*self.scale).max(8.0)), rgb(color));
    }

    fn visible(&self, x: f64, w: f64, cam: f64) -> bool {
        x+w >= cam-20.0 && x <= cam+VIEW_W+20.0
    }

    fn backdrop(&self, cam: f64) {
        // Bandas suaves en el cielo; las montañas se desplazan a diferentes velocidades.
        let mix = |a: u32, b: u32, t: f64| {
            let channel = |shift: u32| {
                let x = f64::from((a >> shift) & 255);
                let y = f64::from((b >> shift) & 255);
                (x+(y-x)*t).round() as u32
            };
            (channel(16)<<16)|(channel(8)<<8)|channel(0)
        };
        for i in 0..48 {
            let t = f64::from(i)/47.0;
            let color = if t < 0.60 { mix(0x25213b,0x9c6468,t/0.60) }
                else { mix(0x9c6468,0xe2a476,(t-0.60)/0.40) };
            self.rect(0.0, f64::from(i)*10.0, VIEW_W, 10.5, color);
        }
        self.circle(765.0-cam*0.045,124.0,58.0,0xf8c783);
        for i in 0..17 {
            let x=(f64::from(i*193+70)-cam*0.08).rem_euclid(1100.0)-30.0;
            self.rect(x,f64::from(20+(i*31)%145),2.0,2.0,0xe7bc9e);
        }
        for i in -1..7 {
            let x=f64::from(i)*250.0-(cam*0.15).rem_euclid(250.0);
            self.poly(&[(x-60.0,340.0),(x+36.0,196.0),(x+145.0,340.0)],0x514959);
            self.poly(&[(x+85.0,340.0),(x+170.0,188.0),(x+278.0,340.0)],0x514959);
            self.poly(&[(x+30.0,340.0),(x+155.0,241.0),(x+290.0,340.0)],0x63515d);
        }
        for i in -1..6 {
            let x=f64::from(i)*340.0-(cam*0.31).rem_euclid(340.0);
            self.poly(&[(x-30.0,425.0),(x+44.0,306.0),(x+80.0,306.0),(x+155.0,425.0)],0x704c56);
            self.poly(&[(x+55.0,425.0),(x+122.0,268.0),(x+191.0,268.0),(x+323.0,425.0)],0x704c56);
            self.rect(x+122.0,268.0,69.0,8.0,0x8b5f62);
            self.rect(x+44.0,306.0,36.0,5.0,0x8b5f62);
        }
        self.rect(0.0,384.0,VIEW_W,96.0,0x503948);
        for i in -1..12 {
            let x=f64::from(i)*98.0-(cam*0.5).rem_euclid(98.0);
            self.rect(x,f64::from(390+(i%3)*4),35.0,3.0,0xa26b5c);
        }
    }

    fn platform(&self,b: Bounds,cam: f64) {
        if !self.visible(b.x,b.w,cam) { return; }
        let x=(b.x-cam).round();
        let y=b.y;
        self.rect(x,y,b.w,b.h,if b.h>20.0 {0x845044} else {0xa5624e});
        self.rect(x,y,b.w,5.0,0xf3bc76);
        self.rect(x,y+5.0,b.w,4.0,0xc58655);
        let start = ((-x).max(0.0)/24.0).floor()*24.0;
        let mut j=start;
        while j<b.w && x+j<=VIEW_W+24.0 {
            self.rect(x+j,y+12.0,10.0_f64.min(b.w-j),4.0,0x694441);
            if b.h>28.0 {
                self.rect(x+j+7.0_f64.min(b.w-j),y+29.0,12.0_f64.min((b.w-j-7.0).max(0.0)),5.0,0x9c6352);
            }
            j+=24.0;
        }
        if b.h>25.0 { self.rect(x,y+b.h-6.0,b.w,6.0,0x68433e); }
    }

    fn crystal(&self,c: &Crystal,cam: f64,t: f64) {
        if c.collected || !self.visible(c.x,20.0,cam) { return; }
        let x=c.x-cam;
        let y=c.y+(t*4.0+c.x*0.02).sin()*3.0;
        self.poly(&[(x,y-12.0),(x+9.0,y-3.0),(x+7.0,y+7.0),(x,y+13.0),(x-7.0,y+7.0),(x-9.0,y-3.0)],0x5bc9ca);
        self.poly(&[(x,y-12.0),(x+9.0,y-3.0),(x,y+6.0),(x-6.0,y-2.0)],0xa7ffdc);
        self.rect(x-2.0,y-4.0,3.0,7.0,0xecffe3);
    }

    fn spikes(&self,b: Bounds,cam: f64) {
        if !self.visible(b.x,b.w,cam) { return; }
        let x=b.x-cam;
        self.rect(x,b.y+b.h-5.0,b.w,5.0,0x793c40);
        for k in 0..(b.w/14.0).ceil() as usize {
            let left=x+k as f64*14.0;
            let right=(x+b.w).min(left+14.0);
            self.poly(&[(left,b.y+b.h-5.0),((left+right)/2.0,b.y),(right,b.y+b.h-5.0)],0xed8c74);
        }
    }

    fn drone(&self,e: &Enemy,cam: f64,t: f64) {
        let b=e.bounds;
        if !e.alive || !self.visible(b.x,b.w,cam) { return; }
        let x=(b.x-cam).round();
        let y=b.y+(t*6.0+b.x).sin()*1.5;
        self.rect(x+3.0,y+12.0,26.0,14.0,0x642e46);
        self.rect(x,y+9.0,32.0,13.0,0xab5762);
        self.rect(x+5.0,y+4.0,22.0,19.0,0xdf8d78);
        self.rect(x+9.0,y+8.0,14.0,8.0,0x3a2a45);
        self.rect(x+13.0+if e.dir>0.0{4.0}else{0.0},y+10.0,4.0,4.0,0xffebac);
        self.rect(x+3.0,y+25.0,8.0,5.0,0x462e3c);
        self.rect(x+21.0,y+25.0,8.0,5.0,0x462e3c);
    }

    fn tower(&self,x: f64,cam: f64,finish: bool,active: bool) {
        if !self.visible(x,36.0,cam) { return; }
        let x=x-cam;
        self.rect(x+8.0,316.0,10.0,86.0,0x3e3d4b);
        self.rect(x,398.0,26.0,4.0,0xe5b378);
        self.rect(x-5.0,309.0,36.0,20.0,0x242c3c);
        self.rect(x-1.0,312.0,28.0,13.0,if active{0x83f2cd}else if finish{0xffb477}else{0x9ca3a8});
        if active || finish { self.rect(x+7.0,282.0,12.0,27.0,if active{0x8cc4b3}else{0xe6ac7a}); }
        if finish { self.text(x+13.0,294.0,11.0,"BALIZA",0xfff0c7); }
    }

    fn robot(&self,p: &Player,cam: f64,t: f64) {
        if p.invincible>0.0 && (t*12.0).floor() as i64%2!=0 { return; }
        let x=(p.bounds.x-cam).round();
        let y=p.bounds.y.round();
        let part=|px:f64,py:f64,w:f64,h:f64,color:u32| {
            let px=if p.facing<0.0 { p.bounds.w-px-w } else { px };
            self.rect(x+px,y+py,w,h,color);
        };
        let gait=if p.grounded && p.vx!=0.0 { ((t*14.0).floor() as i64%2) as f64 } else { 0.0 };
        part(15.0,0.0,3.0,6.0,0x603d39);part(13.0,0.0,7.0,3.0,0xffda87);
        part(4.0,6.0,24.0,19.0,0xa85c40);part(2.0,8.0,28.0,15.0,0xf2aa61);
        part(6.0,9.0,21.0,10.0,0x323a4c);part(13.0,11.0,10.0,6.0,0x7de9d0);part(21.0,12.0,3.0,3.0,0xeaffd6);
        part(6.0,24.0,20.0,11.0,0xcc7849);part(10.0,25.0,12.0,8.0,0xffcc85);part(15.0,27.0,4.0,4.0,0x44515a);
        part(1.0,25.0,5.0,8.0,0xf4af68);part(26.0,25.0,5.0,8.0,0xefa35f);
        part(7.0,34.0-gait*2.0,8.0,6.0,0x343e4c);part(18.0,34.0-(1.0-gait)*2.0,8.0,6.0,0x343e4c);
        part(6.0,38.0-gait*2.0,10.0,2.0,0xa2c3bf);part(17.0,38.0-(1.0-gait)*2.0,10.0,2.0,0xa2c3bf);
    }
}

pub(super) fn draw(ui: &egui::Ui, rect: Rect, game: &Game, overlay: Option<(&str,&str)>) {
    let painter=ui.painter_at(rect);
    let c=Canvas { painter:&painter,rect,scale:(rect.width()/VIEW_W as f32).min(rect.height()/VIEW_H as f32) };
    let cam=game.camera;
    let t=game.time;
    c.backdrop(cam);
    for b in &game.level.platforms { c.platform(Bounds::from(b),cam); }
    for b in &game.level.hazards { c.spikes(Bounds::from(b),cam); }
    for crystal in &game.crystals { c.crystal(crystal,cam,t); }
    for e in &game.enemies { c.drone(e,cam,t); }
    c.tower(f64::from(game.level.checkpoint),cam,false,game.checkpoint);
    c.tower(f64::from(game.level.finish),cam,true,game.state==State::Won);
    c.robot(&game.player,cam,t);
    if game.notice_time>0.0 {
        c.rect(VIEW_W/2.0-190.0,17.0,380.0,34.0,0x1b2732);
        c.text(VIEW_W/2.0,34.0,15.0,game.notice,0xfff0ce);
    }
    if let Some((title,subtitle))=overlay {
        painter.rect_filled(rect,0u8,Color32::from_black_alpha(120));
        c.rect(200.0,160.0,560.0,154.0,0x17212d);
        c.rect(200.0,160.0,560.0,3.0,0xf5a15e);
        c.text(480.0,216.0,34.0,title,0xffd6ac);
        c.text(480.0,256.0,16.0,subtitle,0xdee7ef);
    }
}
