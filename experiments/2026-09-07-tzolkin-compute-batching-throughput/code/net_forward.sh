# Recovered verbatim from session transcript c4bd7590-6b82-4185-8b9a-4915817d4c60,
# subagent agent-a9d30033fc1103274 ('Investigate free compute options'), Bash tool call at 2026-09-07T02:53:47.727Z.
# Ran in that session's scratchpad (since wiped); outputs fed rs/docs/COMPUTE.md §1-2.
S="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/scratchpad"; cat > "$S/net.c" <<'EOF'
// Realistic whole-forward-pass model: 20 sgemm calls over ~17 MB of DISTINCT
// weights (so the weights stream from memory the way they really would),
// plus LayerNorm+GELU between them. Measures us/batch and evals/s.
#include <Accelerate/Accelerate.h>
#include <pthread.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
static double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec+1e-9*t.tv_nsec;}

typedef struct { int m,k,n; float*W; } Layer;
static int NB;                       // batch
static Layer L[64]; static int NL;
static float *X, *Y;

static void add_layer(int k,int n){ L[NL].k=k;L[NL].n=n; L[NL].W=aligned_alloc(64,((size_t)k*n*4+63)&~63ull);
  for(size_t i=0;i<(size_t)k*n;i++) L[NL].W[i]=0.01f; NL++; }

static void build(void){
  NL=0;
  add_layer(600,192); add_layer(282,96); add_layer(73,48); add_layer(45,32); add_layer(248,128); // stem
  add_layer(1184,512);                                                                          // fusion
  for(int b=0;b<6;b++){ add_layer(512,512); add_layer(512,512); }                                // trunk
  add_layer(512,4); add_layer(512,4); add_layer(512,16); add_layer(512,24);                      // value heads
  add_layer(512,4); add_layer(512,3); add_layer(512,7); add_layer(512,2); add_layer(512,51);     // policy heads
  add_layer(512,128); add_layer(512,96);                                                         // pointer queries
  size_t tot=0; for(int i=0;i<NL;i++) tot+=(size_t)L[i].k*L[i].n*4;
  printf("%d GEMMs, %.2f MB of fp32 weights\n",NL,tot/1e6);
}
static void ln_gelu(float*a,int rows,int cols){
  for(int r=0;r<rows;r++){ float*v=a+(size_t)r*cols, s=0,ss=0;
    for(int i=0;i<cols;i++) s+=v[i];
    float mu=s/cols; for(int i=0;i<cols;i++){float d=v[i]-mu; ss+=d*d;}
    float inv=1.0f/sqrtf(ss/cols+1e-5f);
    for(int i=0;i<cols;i++){ float z=(v[i]-mu)*inv; v[i]=0.5f*z*(1.f+tanhf(0.7978845f*(z+0.044715f*z*z*z))); } }
}
static void forward(void){
  for(int i=0;i<NL;i++){
    int m = (i==1)?NB*4 : (i==2||i==3)?NB*6 : NB;
    cblas_sgemm(CblasRowMajor,CblasNoTrans,CblasNoTrans,m,L[i].n,L[i].k,1.f,X,L[i].k,L[i].W,L[i].n,0.f,Y,L[i].n);
    if(L[i].n==512) ln_gelu(Y,m,512);
  }
}
static void*run(void*arg){ int r=*(int*)arg; for(int i=0;i<r;i++) forward(); return NULL; }

int main(int argc,char**argv){
  build();
  X=aligned_alloc(64,4096*1184*4); Y=aligned_alloc(64,4096*1184*4);
  for(size_t i=0;i<4096*1184;i++) X[i]=0.01f;
  printf("\n batch | us/forward | evals/s (1 thr) | GFLOP/s\n");
  int bl[]={1,8,32,64,128,256,512};
  for(int j=0;j<7;j++){ NB=bl[j]; int R= NB<=64?2000:400;
    for(int i=0;i<20;i++) forward();
    double t=now(); for(int i=0;i<R;i++) forward(); double dt=(now()-t)/R;
    printf("%6d | %10.1f | %15.0f | %7.0f\n",NB,dt*1e6,NB/dt,8.44e6*NB/dt/1e9);
  }
  printf("\nthread scaling at batch 128 (2 AMX clusters):\n");
  NB=128; int R=400;
  for(int T=1;T<=8;T*=2){ pthread_t th[8]; int r=R;
    for(int i=0;i<20;i++) forward();
    double t=now(); for(int i=0;i<T;i++) pthread_create(&th[i],NULL,run,&r);
    for(int i=0;i<T;i++) pthread_join(th[i],NULL); double dt=now()-t;
    printf("  %d thr: %8.0f evals/s   %6.0f GFLOP/s\n",T,(double)T*R*NB/dt,8.44e6*T*R*NB/dt/1e9); }
  return 0;
}
EOF
clang -O3 -w -DACCELERATE_NEW_LAPACK -o "$S/net" "$S/net.c" -framework Accelerate -lm 2>&1|grep -i error; VECLIB_MAXIMUM_THREADS=1 "$S/net"
