# Recovered verbatim from session transcript c4bd7590-6b82-4185-8b9a-4915817d4c60,
# subagent agent-a9d30033fc1103274 ('Investigate free compute options'), Bash tool call at 2026-09-07T02:50:20.868Z.
# Ran in that session's scratchpad (since wiped); outputs fed rs/docs/COMPUTE.md §1-2.
S="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/scratchpad"; cat > "$S/amx.c" <<'EOF'
#include <Accelerate/Accelerate.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
static double now(void){ struct timespec t; clock_gettime(CLOCK_MONOTONIC,&t); return t.tv_sec+1e-9*t.tv_nsec; }
static int M=64,K=512,N=512,REPS=6000;
static void*work(void*_a){
  float *A=malloc((size_t)M*K*4),*B=malloc((size_t)K*N*4),*C=malloc((size_t)M*N*4);
  for(size_t i=0;i<(size_t)M*K;i++)A[i]=0.01f; for(size_t i=0;i<(size_t)K*N;i++)B[i]=0.01f;
  for(int i=0;i<REPS;i++) cblas_sgemm(CblasRowMajor,CblasNoTrans,CblasNoTrans,M,N,K,1.f,A,K,B,N,0.f,C,N);
  return NULL;
}
int main(int argc,char**argv){
  printf("threads |  aggregate GFLOP/s | per-thread us/call | scaling\n");
  double base=0;
  for(int T=1;T<=12;T*=2){
    pthread_t th[16]; double t0=now();
    for(int i=0;i<T;i++) pthread_create(&th[i],NULL,work,NULL);
    for(int i=0;i<T;i++) pthread_join(th[i],NULL);
    double dt=now()-t0;
    double gf=2.0*(double)M*N*K*REPS*T/dt/1e9;
    if(T==1) base=gf;
    printf("%7d | %18.1f | %18.2f | %6.2fx\n",T,gf,dt*1e6/REPS,gf/base);
  }
  return 0;
}
EOF
clang -O2 -DACCELERATE_NEW_LAPACK -o "$S/amx" "$S/amx.c" -framework Accelerate 2>&1 | grep -i "error"; echo "=== VECLIB_MAXIMUM_THREADS=1 (one Accelerate thread per app thread) ==="; VECLIB_MAXIMUM_THREADS=1 "$S/amx"
