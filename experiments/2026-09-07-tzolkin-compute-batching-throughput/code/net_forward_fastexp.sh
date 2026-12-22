# Recovered verbatim from session transcript c4bd7590-6b82-4185-8b9a-4915817d4c60,
# subagent agent-a9d30033fc1103274 ('Investigate free compute options'), Bash tool call at 2026-09-07T02:54:30.112Z.
# Ran in that session's scratchpad (since wiped); outputs fed rs/docs/COMPUTE.md §1-2.
S="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/scratchpad"; sed -e 's|static void ln_gelu(float\*a,int rows,int cols){|static inline float fexp(float x){ x=1.f+x*0.00390625f; x*=x;x*=x;x*=x;x*=x; x*=x;x*=x;x*=x;x*=x; return x; }\nstatic void ln_gelu(float*a,int rows,int cols){|' \
 -e 's|v\[i\]=0.5f\*z\*(1.f+tanhf(0.7978845f\*(z+0.044715f\*z\*z\*z)));|v[i]=z/(1.f+fexp(-1.702f*z));|' "$S/net.c" > "$S/net2.c"
grep -n 'fexp\|v\[i\]=' "$S/net2.c"; clang -O3 -w -ffast-math -DACCELERATE_NEW_LAPACK -o "$S/net2" "$S/net2.c" -framework Accelerate -lm 2>&1|grep -i error; echo "=== fast SIMD-friendly GELU (x*sigmoid(1.702x), 8-step exp) ==="; VECLIB_MAXIMUM_THREADS=1 "$S/net2"
