# Recovered verbatim from session transcript c4bd7590-6b82-4185-8b9a-4915817d4c60,
# subagent agent-a9d30033fc1103274 ('Investigate free compute options'), Bash tool call at 2026-09-07T02:52:03.963Z.
# Ran in that session's scratchpad (since wiped); outputs fed rs/docs/COMPUTE.md §1-2.
S="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/scratchpad"; cat > "$S/enc.c" <<'EOF'
// Bound the cost of the CPU-side per-evaluation work described in LEARNING.md 1.x:
//  - zero + fill a [f32;3072] with one-hots / thermometers
//  - copy a 312-byte GameState (node expansion)
//  - hash a 312-byte GameState (transposition index)
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <time.h>
#include <stdint.h>
static double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec+1e-9*t.tv_nsec;}
#define D 3072
typedef struct { uint8_t b[312]; } State;
static float out[D];
static State pool[4096];

// stand-in encoder: memset + ~900 scalar writes with branches (thermometers,
// one-hots) + ~24 "monument score" style loops over the state.
static void encode(const State*s){
  memset(out,0,sizeof out);
  int h=0;
  for(int i=0;i<312;i++) h+= s->b[i];
  for(int i=0;i<600;i++) out[i] = (s->b[i%312] & (1<<(i&7))) ? 1.0f : 0.0f;      // block A
  for(int p=0;p<4;p++) for(int i=0;i<282;i++){                                    // block B, thermometers
    int v = s->b[(i+p*37)%312];
    out[600+p*282+i] = (v > (i&15)*4) ? 1.0f : 0.0f;
  }
  for(int i=0;i<956;i++) out[1728+i] = (float)s->b[(i*7)%312] * (1.0f/255.0f);    // block C
  for(int m=0;m<24;m++){ int acc=0; for(int i=0;i<40;i++) acc+=s->b[(m*13+i)%312]; out[1728+400+m]=acc*0.001f; }
  out[0]+= h*1e-9f;
}
static uint64_t fxhash(const State*s){
  const uint64_t*w=(const uint64_t*)s; uint64_t h=0;
  for(int i=0;i<39;i++) h=(h^w[i])*0x9E3779B97F4A7C15ull, h=(h<<7)|(h>>57);
  return h;
}
int main(void){
  for(size_t i=0;i<sizeof pool;i++) ((uint8_t*)pool)[i]=rand();
  int R=400000; volatile float sink=0; volatile uint64_t hsink=0;
  double t=now(); for(int i=0;i<R;i++){ encode(&pool[i&4095]); sink+=out[17]; }
  printf("encode -> [f32;3072]      : %7.2f us/call\n",(now()-t)*1e6/R);
  State dst; t=now(); for(int i=0;i<R*20;i++){ memcpy(&dst,&pool[i&4095],sizeof(State)); sink+=dst.b[3]; }
  printf("GameState memcpy (312 B)  : %7.4f us/call\n",(now()-t)*1e6/(R*20));
  t=now(); for(int i=0;i<R*20;i++) hsink^=fxhash(&pool[i&4095]);
  printf("GameState hash (312 B)    : %7.4f us/call\n",(now()-t)*1e6/(R*20));
  t=now(); for(int i=0;i<R*4;i++){ memcpy(&dst,&pool[i&4095],sizeof(State)); hsink^=fxhash(&dst); sink+=dst.b[1]; }
  printf("expand = copy+hash        : %7.4f us/call\n",(now()-t)*1e6/(R*4));
  if(sink==12345.678f) printf("%llu\n",(unsigned long long)hsink);
  return 0;
}
EOF
clang -O2 -o "$S/enc" "$S/enc.c" && "$S/enc"
