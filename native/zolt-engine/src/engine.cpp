#include "zolt_engine.h"

#include <cstring>

namespace {
bool starts_with(const char *text, const char *prefix) {
  return std::strncmp(text, prefix, std::strlen(prefix)) == 0;
}
}  // namespace

extern "C" {

const char *zolt_engine_version(void) { return "0.1.0"; }

int zolt_engine_abi(void) { return ZOLT_ENGINE_ABI; }

int zolt_engine_accepts_url(const char *url) {
  if (url == nullptr) {
    return 0;
  }
  return starts_with(url, "https://") || starts_with(url, "http://");
}

}  // extern "C"
