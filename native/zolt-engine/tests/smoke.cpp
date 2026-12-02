#include "zolt_engine.h"

#include <cstring>

int main() {
  if (zolt_engine_abi() != ZOLT_ENGINE_ABI) {
    return 1;
  }
  if (std::strcmp(zolt_engine_version(), "0.1.0") != 0) {
    return 1;
  }
  if (!zolt_engine_accepts_url("https://example.com/")) {
    return 1;
  }
  if (zolt_engine_accepts_url("file:///etc/passwd")) {
    return 1;
  }
  if (zolt_engine_accepts_url(nullptr)) {
    return 1;
  }
  return 0;
}
