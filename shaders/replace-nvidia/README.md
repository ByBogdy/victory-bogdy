# Replacement shaders for NVIDIA cards only

Same naming and rules as `../replace` (`<hash>.<stage>.hlsl`, entry `main`, binds what `../replace`s file of that name binds).
Built into `shader-replace\nvidia\` and read only on an NVIDIA device with `BOGDY_NVIDIA_REPLACE=1`; no other card opens it.
Untested without NVIDIA hardware: a build whose bindings differ from the main file is refused at load.
