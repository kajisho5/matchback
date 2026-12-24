// 架空のライブ会場の絵を描く。カメラ番号と世界時刻だけで絵が決まる。
#include <math.h>
#include <stdint.h>
#include <string.h>
#define P 6.2831853f
static float wob(float t,int k){return sinf(t*.71f+k*1.3f)*.5f+sinf(t*1.93f+k*2.7f)*.3f+sinf(t*4.1f+k*.7f)*.15f+sinf(t*7.7f+k*5.1f)*.05f;}
static uint32_t h32(uint32_t x){x^=x>>16;x*=0x7feb352dU;x^=x>>15;x*=0x846ca68bU;x^=x>>16;return x;}
static int8_t noise_tab[1<<18];static int ready=0;
static void init(void){uint32_t s=77;for(int i=0;i<(1<<18);i++){float a=0;for(int k=0;k<4;k++){s=s*1664525u+1013904223u;a+=(float)(s>>16)/65536.f-.5f;}noise_tab[i]=(int8_t)lrintf(a*7.f);}ready=1;}
typedef struct{float cx,cy,z;int mir;float r,g,b;}Cam;
static Cam camera(int c,float t){Cam k={0,0,1.15f,0,1,1,1};
 if(c==2){k.cx=.12f+.34f*sinf(t*.17f)+.045f*wob(t*1.7f,3);k.cy=.12f+.035f*wob(t*1.9f,8);k.z=.42f+.09f*sinf(t*.11f+1);k.r=1.04f;k.b=.95f;}
 if(c==3){k.cx=-.32f+.10f*sinf(t*.09f);k.cy=.08f;k.z=.62f;k.g=.98f;k.b=1.06f;}
 if(c==4){k.cx=.42f+.02f*sinf(t*.05f);k.cy=.02f;k.z=.80f+.06f*sinf(t*.07f+2);k.mir=1;k.r=.97f;k.b=1.03f;}
 return k;}
static int W_,H_;static uint8_t*O;static Cam K;
static void blob(float u,float v,float ru,float rv,float cr,float cg,float cb){ // だ円（縁をぼかす）
 float asp=(float)W_/H_;float sx=(u-K.cx)/(K.z*asp);if(K.mir)sx=-sx;float x0=(sx+.5f)*W_,y0=((v-K.cy)/K.z+.5f)*H_;
 float rx=ru/(K.z*asp)*W_,ry=rv/K.z*H_;int a=(int)fmaxf(0,x0-rx-2),b=(int)fminf(W_-1,x0+rx+2),c=(int)fmaxf(0,y0-ry-2),d=(int)fminf(H_-1,y0+ry+2);
 for(int y=c;y<=d;y++)for(int x=a;x<=b;x++){float dx=(x-x0)/rx,dy=(y-y0)/ry,e=sqrtf(dx*dx+dy*dy);float m=(1.f-e)*fminf(rx,ry)*.8f+.5f;if(m<=0)continue;if(m>1)m=1;
  float sh=.75f+.25f*(-dy);uint8_t*p=O+(y*W_+x)*3;p[0]+=(cr*sh*255-p[0])*m;p[1]+=(cg*sh*255-p[1])*m;p[2]+=(cb*sh*255-p[2])*m;}}
void render(int cam,double td,int W,int H,uint8_t*out,uint32_t seed){if(!ready)init();W_=W;H_=H;O=out;float t=(float)td;K=camera(cam,t);
 int music=(t>60&&t<125)||t>=165;float bpm=t<150?124.f:96.f,t0=t<150?60.f:165.f;float bt=(t-t0)*bpm/60.f;int bar=(int)(bt/4);float ph=bt-floorf(bt);
 float lev=music?.50f+.50f*expf(-ph*5.f):.62f+.012f*sinf(t*.6f);if(t>125&&t<131)lev=.95f;if(t<12)lev=.35f+.02f*t;
 float br[8],bg[8],bb[8],bx[8],ba[8],bs[8],bc[8];
 for(int i=0;i<8;i++){uint32_t q=h32(i*31+(music?bar/2*7+(t<150?1:900):5));br[i]=.25f+.75f*((q&255)/255.f);bg[i]=.2f+.6f*((q>>8&255)/255.f);bb[i]=.3f+.7f*((q>>16&255)/255.f);
  bx[i]=-1.4f+.4f*i;ba[i]=music?.55f*sinf(P*(.13f+.031f*i)*t+i*1.9f)+.25f*wob(t*1.3f,i+20):-.35f+.1f*i;bs[i]=sinf(ba[i]);bc[i]=cosf(ba[i]);}
 int slide=t<45?0:t<52?1:t<140?2:t<149?3:4;float asp=(float)W/H;
 float rowr[1280],rowg[1280],rowb[1280];uint32_t nz=h32(seed);
 for(int y=0;y<H;y++){float v=((y+.5f)/H-.5f)*K.z+K.cy;float base=.055f+.035f*(1-v);if(v>.5f)base=.10f+.05f*(v-.5f);
  #pragma GCC ivdep
  for(int x=0;x<W;x++){float s=((x+.5f)/W-.5f);if(K.mir)s=-s;float u=s*K.z*asp+K.cx;float r=base*1.1f,g=base,b=base*1.25f;
   float in=(fabsf(u)<.92f&&v>-.78f&&v<.02f)?1.f:0.f;
   float m1=.34f+.26f*sinf(6*u+2.1f*t)*sinf(5*v-1.3f*t)+.16f*sinf(13*u-3.3f*t+4*v);
   float sl=.55f+.18f*sinf(floorf(u*7+slide*3)*2.3f+floorf(v*9+slide)*4.1f);float sc=music?m1:sl;
   r+=in*sc*(music?.55f:.62f)*(.6f+.4f*lev);g+=in*sc*(music?.35f:.62f)*(.6f+.4f*lev);b+=in*sc*(music?.85f:.66f)*(.6f+.4f*lev);
   rowr[x]=r;rowg[x]=g;rowb[x]=b;}
  float dyb=v+1.05f;
  for(int i=0;i<8;i++){float px=bx[i]+bs[i]/bc[i]*dyb,wd=(.02f+.055f*dyb);float iw=1.f/(wd*wd),am=lev*.55f/(1.f+.8f*dyb);
   #pragma GCC ivdep
   for(int x=0;x<W;x++){float s=((x+.5f)/W-.5f);if(K.mir)s=-s;float u=s*K.z*asp+K.cx;float d=(u-px)*bc[i];float q=d*d*iw;float e=1.f/(1.f+q+q*q*q);e*=am;rowr[x]+=e*br[i];rowg[x]+=e*bg[i];rowb[x]+=e*bb[i];}}
  uint8_t*p=out+y*W*3;const int8_t*n=noise_tab+((nz+(uint32_t)y*7919u)&((1<<18)-1-4096));
  for(int x=0;x<W;x++){float r=rowr[x]*K.r*255,g=rowg[x]*K.g*255,b=rowb[x]*K.b*255;
   p[x*3]=r>255?255:(uint8_t)r;p[x*3+1]=g>255?255:(uint8_t)g;p[x*3+2]=b>255?255:(uint8_t)b;}
 }
 int np=music?4:2;for(int i=0;i<np;i++){float X=music?-.85f+.55f*i:(i?.38f:-.30f);float am=music?1.f:.035f;
  float x=X+am*.13f*wob(t*(music?.9f:.5f),i*3),bob=am*.035f*fabsf(sinf(P*.5f*bt+i))*(music?1.f:0.f);float y=.22f-bob;float li=.35f+.5f*lev;
  float cr=(.35f+.4f*((h32(i+9)&255)/255.f))*li,cg=(.25f+.4f*((h32(i+19)&255)/255.f))*li,cb=(.3f+.4f*((h32(i+29)&255)/255.f))*li;
  blob(x-.035f,y+.32f,.028f,.17f,cr*.5f,cg*.5f,cb*.55f);blob(x+.035f,y+.32f,.028f,.17f,cr*.5f,cg*.5f,cb*.55f);
  float a1=music?.7f+.8f*wob(t*2.3f,i+40):.12f+.05f*wob(t*1.1f,i+40),a2=music?-.6f+.9f*wob(t*2.1f,i+50):-.10f+.06f*wob(t*.9f,i+50);
  for(int q=1;q<=5;q++){blob(x+.05f+.032f*q*sinf(a1),y-.05f+.032f*q*cosf(a1),.017f,.022f,cr,cg,cb);blob(x-.05f+.032f*q*sinf(a2),y-.05f+.032f*q*cosf(a2),.017f,.022f,cr,cg,cb);}
  blob(x,y+.04f,.068f,.15f,cr,cg,cb);float hx=x+am*.02f*wob(t*1.6f,i+60),hy=y-.17f+am*.012f*wob(t*2.2f,i+70);blob(hx,hy,.042f,.055f,.86f*li,.68f*li,.56f*li);}
 if(!music){blob(.38f,.42f,.10f,.17f,.20f*lev,.14f*lev,.10f*lev);}
 for(int i=0;i<16;i++){float x=-1.5f+.2f*i+.012f*wob(t*.6f,i+80);blob(x,.86f+.02f*((h32(i)&255)/255.f)+.006f*wob(t*.8f,i+90),.055f,.075f,.03f,.03f,.045f);}
 for(int y=0;y<H;y++){uint8_t*p=out+y*W*3;const int8_t*n=noise_tab+(h32(nz+(uint32_t)y)&((1<<18)-1-8192));
  for(int x=0;x<W*3;x++){int q=p[x]+n[x];p[x]=q<0?0:q>255?255:q;}}
}
