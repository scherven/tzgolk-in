# Recovered verbatim from session transcript c4bd7590-6b82-4185-8b9a-4915817d4c60,
# subagent agent-a9d30033fc1103274 ('Investigate free compute options'), Bash tool call at 2026-09-07T02:49:33.929Z.
# Ran in that session's scratchpad (since wiped); outputs fed rs/docs/COMPUTE.md §1-2.
mkdir -p "/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/scratchpad" && cd "/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/scratchpad" && cat > gemm.c <<'EOF'
#include <Accelerate/Accelerate.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

static double now(void){ struct timespec t; clock_gettime(CLOCK_MONOTONIC,&t); return t.tv_sec + 1e-9*t.tv_nsec; }

static void bench(int M,int K,int N,int reps){
  float *A=malloc((size_t)M*K*4), *B=malloc((size_t)K*N*4), *C=malloc((size_t)M*N*4);
  for(size_t i=0;i<(size_t)M*K;i++) A[i]=(float)rand()/RAND_MAX-0.5f;
  for(size_t i=0;i<(size_t)K*N;i++) B[i]=(float)rand()/RAND_MAX-0.5f;
  for(int i=0;i<5;i++) cblas_sgemm(CblasRowMajor,CblasNoTrans,CblasNoTrans,M,N,K,1.0f,A,K,B,N,0.0f,C,N);
  double t0=now();
  for(int i=0;i<reps;i++) cblas_sgemm(CblasRowMajor,CblasNoTrans,CblasNoTrans,M,N,K,1.0f,A,K,B,N,0.0f,C,N);
  double dt=(now()-t0)/reps;
  double gf=2.0*M*N*K/dt/1e9;
  printf("%5d x %5d x %5d : %9.2f us  %8.1f GFLOP/s\n",M,K,N,dt*1e6,gf);
  free(A);free(B);free(C);
}

int main(void){
  printf("--- single sgemm, shapes from the net (K=N=512 trunk) ---\n");
  int bs[]={1,4,8,16,32,64,128,256,512,1024,2048};
  for(int i=0;i<11;i++) bench(bs[i],512,512, bs[i]<=256?20000:2000);
  printf("--- stem fusion 1184 -> 512 ---\n");
  for(int i=0;i<11;i++) bench(bs[i],1184,512, bs[i]<=256?10000:1000);
  printf("--- reference big shapes (compare to LEARNING.md 4.4) ---\n");
  bench(8,256,256,50000); bench(64,256,256,50000); bench(256,256,256,20000);
  bench(1024,1024,1024,500); bench(2048,2048,2048,100);
  return 0;
}
EOF
clang -O2 -o gemm gemm.c -framework Accelerate 2>&1 | head -5 && echo "compiled" && VECLIB_MAXIMUM_THREADS=1 ./gemm
