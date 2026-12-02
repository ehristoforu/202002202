#ifndef ZOLT_ENGINE_H
#define ZOLT_ENGINE_H

#ifdef __cplusplus
extern "C" {
#endif

/* ABI version of this early engine surface. */
#define ZOLT_ENGINE_ABI 1

const char *zolt_engine_version(void);
int zolt_engine_abi(void);

/* Returns 1 when a URL is a plain http(s) URL suitable for the engine.
   Placeholder for the M9+ navigation layer, not used by the system webview. */
int zolt_engine_accepts_url(const char *url);

#ifdef __cplusplus
}
#endif

#endif
