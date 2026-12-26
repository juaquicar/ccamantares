//! GLSL ES 3.00. Los colores entran en lineal; la composición final aplica tono y gamma.

const COMUN: &str = r#"#version 300 es
precision highp float; precision highp int; precision highp sampler2DShadow;
uniform mat4 u_vp; uniform vec3 u_ojo; uniform float u_t; uniform float u_niebla;
uniform vec3 u_c_horizonte, u_c_cielo, u_c_sol, u_c_amb, u_sol; uniform float u_noche;
uniform vec2 u_pantalla; uniform float u_px;
float azar(vec2 p){ p=fract(p*vec2(.1031,.1030)); p+=dot(p,p.yx+33.33); return fract((p.x+p.y)*p.x); }
vec3 niebla(vec3 c, vec3 p){ float d=length(p-u_ojo)/u_niebla; return mix(c,u_c_horizonte,1.-exp(-d*d)); }
"#;

const SOMBRA: &str = r#"
uniform highp sampler2DShadow u_sombra; uniform mat4 u_vps; uniform float u_con_sombra;
float sombra(vec3 p){
  if(u_con_sombra<.5) return 1.;
  vec4 q=u_vps*vec4(p,1.); vec3 s=q.xyz*.5+.5;
  if(any(lessThan(s,vec3(0.)))||any(greaterThan(s,vec3(1.)))) return 1.;
  s.z-=.0012; float e=1./2048.;
  float r=texture(u_sombra,s+vec3(-e,-e,0))+texture(u_sombra,s+vec3(e,-e,0))+texture(u_sombra,s+vec3(-e,e,0))+texture(u_sombra,s+vec3(e,e,0));
  vec2 b=smoothstep(.5,.42,abs(s.xy-.5)); return mix(1.,r*.25,b.x*b.y);
}
"#;

pub const PLENA_V: &str = r#"#version 300 es
out vec2 v; void main(){ v=vec2((gl_VertexID<<1)&2,gl_VertexID&2); gl_Position=vec4(v*2.-1.,1.,1.); }"#;

const CIELO_F: &str = r#"
in vec2 v; out vec4 o; uniform vec3 u_der,u_arr,u_del; uniform vec2 u_tan,u_desp;
void main(){
  vec2 n=v*2.-1.-u_desp; vec3 d=normalize(u_del+u_der*n.x*u_tan.x+u_arr*n.y*u_tan.y);
  float h=max(d.z,0.); vec3 c=mix(u_c_horizonte,u_c_cielo,1.-exp(-h*5.));
  float s=max(dot(d,u_sol),0.);
  c+=u_c_sol*(pow(s,900.)*8.+pow(s,24.)*.25)*(1.-u_noche*.97);
  if(u_noche>.5&&d.z>0.){
    vec2 q=d.xy/(d.z+.35)*150.; vec2 i=floor(q); float r=azar(i);
    vec2 f=fract(q)-.5-(vec2(azar(i+7.),azar(i+3.))-.5)*.7;
    c+=step(.955,r)*smoothstep(.13,.0,length(f))*(.35+.65*sin(u_t*(.6+r*2.)+r*90.)*.5+.3)*vec3(.8,.88,1.)*smoothstep(0.,.25,d.z);
    // Antares, la estrella roja
    vec3 a=normalize(vec3(-.35,.8,.30)); float g=max(dot(d,a),0.);
    c+=vec3(1.,.09,.05)*(pow(g,60000.)*9.+pow(g,2500.)*.7+pow(g,160.)*.05)*(.9+.1*sin(u_t*2.3));
  }
  o=vec4(c,1.);
}"#;

const SUELO_V: &str = r#"
layout(location=0) in vec2 a_p; layout(location=1) in float a_k;
uniform vec3 u_o; uniform float u_paso; out vec3 p; flat out float k; out vec2 m;
void main(){ m=a_p*u_paso; p=vec3(m,0.)+u_o; k=a_k; gl_Position=u_vp*vec4(p,1.); }"#;

// k: 0 agua, 1 verde; +10 en el mapa de España (10 España, 11 vecinos, 12 Sevilla), 20 mar
const SUELO_F: &str = r#"
in vec3 p; flat in float k; in vec2 m; out vec4 o;
uniform vec3 u_c_agua,u_c_verde,u_c_tierra,u_c_vecino,u_c_mar,u_c_marca; uniform float u_base; uniform vec2 u_org;
void main(){
  float t=k+u_base; vec3 c;
  if(t<.5||t>19.5){
    c=t<.5?u_c_agua:u_c_mar;
    if(t<.5){ vec2 q=m*.045; float w=sin(q.x*3.+u_t*.7)*sin(q.y*4.3-u_t*.5)+sin((q.x+q.y)*7.+u_t)*.5; c*=1.+w*.14*exp(-length(p-u_ojo)/2500.); }
  } else if(t<1.5) c=u_c_verde;
  else {
    c=t<10.5?u_c_tierra:t<11.5?u_c_vecino:mix(u_c_tierra,u_c_marca,smoothstep(40000.,300000.,length(u_ojo))*.5);
    // Malla de puntos que cambia de escala con la altura
    float e=exp2(floor(log2(length(u_ojo)*.03))); 
    vec2 g=abs(fract((p.xy+u_org)/e)-.5); float w=length(fwidth(p.xy/e))*.7;
    float pt=smoothstep(.055+w,.055,length(.5-g)); c+=(u_c_horizonte*.6+.006)*pt*(u_noche>.5?1.:-.12)*clamp(1.-w*3.,0.,1.);
  }
  c*=mix(.52,1.,sombra(p));
  o=vec4(niebla(c,p),1.);
}"#;

const VIA_V: &str = r#"
layout(location=0) in vec4 a_ab; layout(location=1) in float a_d; layout(location=2) in vec2 a_c;
uniform vec3 u_o; uniform float u_paso; uniform float u_ancho; uniform float u_min;
out vec3 p; out vec2 uv; flat out vec2 c; out float px;
void main(){
  vec2 a=a_ab.xy*u_paso,b=a_ab.zw*u_paso; vec2 d=b-a; float l=max(length(d),.01); d/=l;
  float e=float(gl_VertexID&1), s=float(gl_VertexID>>1)*2.-1.;
  vec2 q=mix(a,b,e)+u_o.xy; px=length(vec3(q,0.)-u_ojo)*u_px;
  float real=u_ancho>0.?0.:a_c.x<.5?11.:a_c.x<1.5?8.5:a_c.x<2.5?7.:a_c.x<3.5?5.5:a_c.x<4.5?3.6:a_c.x<5.5?2.6:1.6;
  float mn=u_ancho>0.?u_ancho:a_c.x<.5?1.15:a_c.x<1.5?.85:a_c.x<2.5?.7:a_c.x<3.5?.5:.32;
  float w=max(real,mn*px*u_min);
  q+=d*(e*2.-1.)*w*.5+vec2(-d.y,d.x)*s*w;
  p=vec3(q,0.); uv=vec2(a_d*u_paso+e*l,s*w); c=vec2(a_c.x,w); gl_Position=u_vp*vec4(p,1.);
}"#;

const VIA_F: &str = r#"
in vec3 p; in vec2 uv; flat in vec2 c; in float px; out vec4 o;
uniform vec3 u_c_via,u_c_via2; uniform float u_ancho,u_alfa,u_trafico;
void main(){
  float k=c.x; vec3 r=mix(u_c_via,u_c_via2,clamp(k/4.5,0.,1.)); float a=u_alfa;
  if(u_ancho<=0.){
    a*=k<3.5?1.:mix(.85,.0,smoothstep(3.,14.,px)); if(k>5.5){ r*=.7; a*=.6; }
    r*=mix(.55,1.,sombra(p));
    if(k<3.5&&u_trafico>.0){
      float w=c.y, lado=sign(uv.y), esp=max(46.+k*16.,exp2(ceil(log2(px*26.))));
      float v=(k<.5?26.:13.)*(lado>0.?1.:-1.); float carril=floor(abs(uv.y)/w*(k<1.5?2.:1.));
      float s=(uv.x-u_t*v)/esp+carril*.37+k*.21; float id=floor(s), f=(fract(s)-.5)*esp;
      float hay=step(.42,azar(vec2(id,lado*3.+carril)));
      float largo=max(3.5,px*2.2); float y=(fract(abs(uv.y)/w*(k<1.5?2.:1.))-.5)*w;
      float g=exp(-f*f/(largo*largo))*exp(-y*y/max(.9,px*px*1.6));
      vec3 luz=lado>0.?vec3(1.,.86,.62):vec3(1.,.13,.06);
      r+=luz*g*hay*u_trafico*2.2;
    }
  }
  o=vec4(niebla(r,p),a);
}"#;

const PARED_V: &str = r#"
layout(location=0) in vec4 a_ab; layout(location=1) in vec2 a_z; layout(location=2) in float a_g; layout(location=3) in float a_s;
uniform vec3 u_o; uniform float u_paso, u_edad; uniform highp sampler2D u_grupos; uniform float u_g0;
out vec3 p; out vec2 uv; flat out vec3 n; flat out float s; flat out vec4 g; flat out float h;
void main(){
  vec2 a=a_ab.xy*u_paso,b=a_ab.zw*u_paso; float e=float(gl_VertexID&1),t=float(gl_VertexID>>1);
  float cr=clamp(u_edad*1.7-a_s/255.*.7,0.,1.); cr=1.-pow(1.-cr,3.);
  vec2 d=b-a; float l=max(length(d),.001); vec2 z=a_z*u_paso*cr;
  g=a_g>.5?texelFetch(u_grupos,ivec2(int(a_g+u_g0),0),0):vec4(0.);
  p=vec3(mix(a,b,e),mix(z.x,z.y,t))+u_o; uv=vec2(e*l,p.z); n=vec3(d.y,-d.x,0.)/l; s=a_s/255.; h=z.y;
  gl_Position=u_vp*vec4(p,1.);
}"#;

const TEJADO_V: &str = r#"
layout(location=0) in vec2 a_p; layout(location=1) in float a_z; layout(location=2) in float a_g; layout(location=3) in float a_s;
uniform vec3 u_o; uniform float u_paso, u_edad; uniform highp sampler2D u_grupos; uniform float u_g0;
out vec3 p; out vec2 uv; flat out vec3 n; flat out float s; flat out vec4 g; flat out float h;
void main(){
  float cr=clamp(u_edad*1.7-a_s/255.*.7,0.,1.); cr=1.-pow(1.-cr,3.);
  g=a_g>.5?texelFetch(u_grupos,ivec2(int(a_g+u_g0),0),0):vec4(0.);
  h=a_z*u_paso*cr; p=vec3(a_p*u_paso,h)+u_o; uv=a_p*u_paso; n=vec3(0,0,1); s=a_s/255.; gl_Position=u_vp*vec4(p,1.);
}"#;

// g: color del grupo y, en alfa, cuánto se enciende (0 nada, ~.5 sede, 1 elegida)
const EDIFICIO_F: &str = r#"
in vec3 p; in vec2 uv; flat in vec3 n; flat in float s; flat in vec4 g; flat in float h; out vec4 o;
uniform vec3 u_c_muro,u_c_muro2,u_c_teja,u_c_azotea,u_c_cristal; uniform float u_ventanas,u_apagado;
void main(){
  bool techo=n.z>.5; vec3 c; float brillo=0.; vec3 luzv=vec3(0.);
  if(techo){
    c=h<15.?mix(u_c_teja,u_c_azotea,step(.62,s)):u_c_azotea; c*=.82+.3*fract(s*7.);
  } else {
    c=mix(u_c_muro,u_c_muro2,fract(s*13.)); c*=mix(.62,1.,smoothstep(0.,min(h,16.),uv.y));
    if(u_ventanas>.5&&h>3.){
      vec2 q=vec2(uv.x/3.1+s*5.,uv.y/3.2); vec2 w=fwidth(q); vec2 f=abs(fract(q)-.5);
      vec2 m2=smoothstep(vec2(.27,.31)+w*.7,vec2(.27,.31)-w*.7,f); float nitida=clamp(1.-max(w.x,w.y)*1.5,0.,1.);
      float v=mix(.30,m2.x*m2.y,nitida);
      float r=azar(floor(q)+vec2(s*91.,s*37.)); float enc=step(.81,r+.06*sin(s*40.+floor(u_t*.15+r*9.)));
      enc=mix(.19,enc,nitida);
      vec3 cal=mix(vec3(1.,.56,.2),vec3(.72,.85,1.),step(.86,fract(r*17.)));
      luzv=cal*v*enc*u_noche*(.65+.6*fract(r*31.))*mix(2.3,1.25,nitida);
      c=mix(c,u_c_cristal,v*(1.-u_noche*.4)*.75);
    }
  }
  vec3 L=u_sol; float dif=max(dot(n,L),0.); float sm=dif>0.?sombra(p+n*.6):0.;
  vec3 am=u_c_amb*(techo?1.:.72+.12*n.x-.1*n.y);
  vec3 r=c*(am+u_c_sol*dif*sm)+luzv*mix(1.,.45,u_apagado);
  if(!techo){ vec3 v=normalize(p-u_ojo); float fr=pow(1.-abs(dot(v,n)),4.); r+=u_c_cielo*fr*.35; }
  r*=mix(1.,mix(.8,.5,u_noche),u_apagado);
  if(g.a>.01){
    vec3 gc=g.rgb*g.rgb; float on=g.a; float y=techo?1.:clamp(uv.y/max(h,1.),0.,1.);
    float barre=exp(-pow((fract(u_t*.22+s*.3)*1.5-.25-y)*7.,2.));
    float el=smoothstep(.7,1.,on);
    vec3 e=gc*(techo?.85:.18+.5*y*y+barre*.5)*(on*1.1+el*(1.1+.4*sin(u_t*4.)));
    r=mix(r,r*.35+gc*c*2.,on*.7)+e*mix(.55,1.25,u_noche);
  }
  o=vec4(niebla(r,p),1.);
}"#;

pub const SOMBRA_F: &str = r#"#version 300 es
precision mediump float; void main(){}"#;

// Haces de luz: un rectángulo que mira a la cámara, de ancho constante en píxeles.
const HAZ_V: &str = r#"
layout(location=0) in vec4 a_p; layout(location=1) in vec4 a_c; layout(location=2) in vec2 a_m;
uniform vec3 u_der,u_arr; uniform int u_tipo; uniform float u_fino; out vec2 v; out vec4 c; out float f;
void main(){
  vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1); v=vec2(q.x*2.-1.,q.y); c=a_c; f=a_m.y;
  vec3 b=a_p.xyz; vec3 w;
  if(u_tipo==0){ w=b+vec3(0,0,a_p.w*q.y); float px=length(w-u_ojo)*u_px; vec2 r=normalize(u_der.xy); w.xy+=r*v.x*px*a_m.x*2.4; }
  else if(u_tipo==1){ v=q*2.-1.; w=b+vec3(0,0,a_p.w); float px=length(w-u_ojo)*u_px; w+=(u_der*v.x+u_arr*v.y)*px*a_m.x*2.6; }
  else { v=q*2.-1.; w=vec3(b.xy+v*a_p.w,.4); }
  gl_Position=u_vp*vec4(w,1.); if(u_tipo==1) gl_Position.z-=.0008*gl_Position.w;
}"#;
const HAZ_F: &str = r#"
in vec2 v; in vec4 c; in float f; out vec4 o; uniform int u_tipo; uniform float u_dia,u_fino;
void main(){
  vec3 k=c.rgb*c.rgb; float a;
  if(u_tipo==0){
    float x=v.x*v.x; float nuc=exp(-x*mix(70.,110.,u_fino)), halo=exp(-x*9.)*.30*(1.-u_fino); float sube=.65+.6*pow(.5+.5*sin((v.y*2.2-u_t*.55+f)*6.283),6.);
    a=(nuc*sube+halo)*(.32+.68*v.y)*smoothstep(0.,.02,v.y);
    vec3 l=mix(k,vec3(1.),nuc*.16*(1.-u_fino))*mix(1.7,1.15,u_fino); 
    o=u_dia>.5?vec4(k*.9*min(a*1.1,1.)*c.a,min(a*1.1,1.)*c.a):vec4(l*a*c.a,0.);
  } else if(u_tipo==1){
    float r=length(v)*2.6; if(r>2.6) discard; float d=fwidth(r);
    float bola=smoothstep(1.+d,1.-d,r); float z=sqrt(max(1.-r*r,0.)); vec3 n=vec3(v*2.6,z);
    float l=.55+.6*max(dot(n,normalize(vec3(-.4,.6,.7))),0.); float es=pow(max(dot(n,normalize(vec3(-.35,.5,.8))),0.),30.);
    vec3 e=(k*l*(u_dia>.5?1.:mix(1.7,.95,u_fino))+es*mix(.8,.25,u_fino))*bola; float h=exp(-max(r-1.,0.)*3.2)*(1.-bola)*.55*(1.-u_fino);
    // De cerca, un borde oscuro separa cada bola de sus vecinas y del fondo.
    float borde=smoothstep(1.42+d,1.42-d,r)*(1.-bola)*.7*u_fino;
    o=vec4((e+k*h*(u_dia>.5?.4:1.))*c.a,max(max(bola,borde),u_dia>.5?h*.5:0.)*c.a);
  } else {
    float r=length(v); float d=fwidth(r)*1.3; float on=0.;
    for(int i=0;i<3;i++){ float q=fract(u_t*.28+float(i)/3.); on+=smoothstep(d*1.6+.008,0.,abs(r-q))*(1.-q); }
    a=on+smoothstep(1.,0.,r)*.16; if(r>1.) discard; o=vec4(k*a*c.a*(u_dia>.5?1.:1.5),u_dia>.5?a*c.a:0.);
  }
}"#;

const ARCO_V: &str = r#"
layout(location=0) in vec4 a_ab; layout(location=1) in vec4 a_c; layout(location=2) in vec2 a_m;
out vec2 v; out vec4 c; out float f;
vec3 en(float t){ return vec3(mix(a_ab.xy,a_ab.zw,t),a_m.x*4.*t*(1.-t)); }
void main(){
  float t=float(gl_VertexID>>1)/40.,s=float(gl_VertexID&1)*2.-1.;
  vec3 w=en(t); vec4 p=u_vp*vec4(w,1.),q=u_vp*vec4(en(t+.012),1.),r=u_vp*vec4(en(t-.012),1.);
  vec2 d=(q.xy/max(q.w,1.)-r.xy/max(r.w,1.))*u_pantalla; d=length(d)>1e-6?normalize(d):vec2(1,0);
  p.xy+=vec2(-d.y,d.x)*s*3.6/u_pantalla*p.w*2.; v=vec2(t,s); c=a_c; f=a_m.y; gl_Position=p;
}"#;
const ARCO_F: &str = r#"
in vec2 v; in vec4 c; in float f; out vec4 o; uniform float u_dia;
void main(){
  vec3 k=c.rgb*c.rgb; float n=exp(-v.y*v.y*7.); float q=fract(v.x-u_t*.22-f);
  float a=n*(.30+1.5*pow(q,14.))*smoothstep(0.,.04,v.x)*smoothstep(1.,.96,v.x)*c.a;
  o=u_dia>.5?vec4(k*min(a*1.3,1.),min(a*1.3,1.)):vec4(k*a*1.5,0.);
}"#;

pub const BAJA_F: &str = r#"#version 300 es
precision highp float; in vec2 v; out vec4 o; uniform sampler2D u_a; uniform vec2 u_e; uniform float u_umbral;
void main(){
  vec3 c=texture(u_a,v).rgb*4.; c+=texture(u_a,v+u_e*vec2(1,1)).rgb+texture(u_a,v+u_e*vec2(-1,1)).rgb+texture(u_a,v+u_e*vec2(1,-1)).rgb+texture(u_a,v-u_e).rgb;
  c/=8.; if(u_umbral>0.){ float l=max(c.r,max(c.g,c.b)); c*=smoothstep(u_umbral*.6,u_umbral*1.6,l); c=min(c,vec3(6.)); }
  o=vec4(c,1.);
}"#;
pub const SUBE_F: &str = r#"#version 300 es
precision highp float; in vec2 v; out vec4 o; uniform sampler2D u_a; uniform vec2 u_e;
void main(){
  vec3 c=(texture(u_a,v+u_e*vec2(1,1)).rgb+texture(u_a,v+u_e*vec2(-1,1)).rgb+texture(u_a,v+u_e*vec2(1,-1)).rgb+texture(u_a,v-u_e).rgb)*2.;
  c+=texture(u_a,v+u_e*vec2(2,0)).rgb+texture(u_a,v-u_e*vec2(2,0)).rgb+texture(u_a,v+u_e*vec2(0,2)).rgb+texture(u_a,v-u_e*vec2(0,2)).rgb;
  o=vec4(c/12.,1.);
}"#;
pub const FINAL_F: &str = r#"#version 300 es
precision highp float; in vec2 v; out vec4 o; uniform sampler2D u_a,u_b; uniform float u_flor,u_expo,u_t;
vec3 aces(vec3 x){ return clamp((x*(2.51*x+.03))/(x*(2.43*x+.59)+.14),0.,1.); }
void main(){
  vec3 flor=texture(u_b,v).rgb*u_flor; vec2 q=v-.5; float vi=u_expo*(1.-dot(q,q)*.55); ivec2 i=ivec2(gl_FragCoord.xy),m=textureSize(u_a,0)-1;
  #define TONO(d) pow(aces((texelFetch(u_a,clamp(i+d,ivec2(0),m),0).rgb+flor)*vi),vec3(1./2.2))
  vec3 c=TONO(ivec2(0)); vec3 e=(TONO(ivec2(1,0))+TONO(ivec2(-1,0))+TONO(ivec2(0,1))+TONO(ivec2(0,-1)))*.25;
  // Enfoque suave, con tope para que no salgan halos.
  c=clamp(c+clamp((c-e)*.45,-.06,.06),0.,1.); float r=fract(sin(dot(gl_FragCoord.xy,vec2(12.9898,78.233)))*43758.5453); o=vec4(c+(r-.5)/255.,1.);
}"#;

pub fn cielo() -> [String; 2] {
    [PLENA_V.into(), format!("{COMUN}{CIELO_F}")]
}
pub fn suelo() -> [String; 2] {
    [format!("{COMUN}{SUELO_V}"), format!("{COMUN}{SOMBRA}{SUELO_F}")]
}
pub fn via() -> [String; 2] {
    [format!("{COMUN}{VIA_V}"), format!("{COMUN}{SOMBRA}{VIA_F}")]
}
pub fn pared() -> [String; 2] {
    [format!("{COMUN}{PARED_V}"), format!("{COMUN}{SOMBRA}{EDIFICIO_F}")]
}
pub fn tejado() -> [String; 2] {
    [format!("{COMUN}{TEJADO_V}"), format!("{COMUN}{SOMBRA}{EDIFICIO_F}")]
}
pub fn pared_sombra() -> [String; 2] {
    [format!("{COMUN}{PARED_V}"), SOMBRA_F.into()]
}
pub fn tejado_sombra() -> [String; 2] {
    [format!("{COMUN}{TEJADO_V}"), SOMBRA_F.into()]
}
pub fn haz() -> [String; 2] {
    [format!("{COMUN}{HAZ_V}"), format!("{COMUN}{HAZ_F}")]
}
pub fn arco() -> [String; 2] {
    [format!("{COMUN}{ARCO_V}"), format!("{COMUN}{ARCO_F}")]
}
