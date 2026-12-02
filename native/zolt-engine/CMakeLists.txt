cmake_minimum_required(VERSION 3.16)
project(zolt_engine LANGUAGES CXX VERSION 0.1.0)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

add_library(zolt_engine STATIC src/engine.cpp)
target_include_directories(zolt_engine PUBLIC include)
target_compile_options(zolt_engine PRIVATE
  $<$<CXX_COMPILER_ID:MSVC>:/W4>
  $<$<NOT:$<CXX_COMPILER_ID:MSVC>>:-Wall -Wextra -Wpedantic>
)

enable_testing()
add_executable(zolt_engine_smoke tests/smoke.cpp)
target_link_libraries(zolt_engine_smoke PRIVATE zolt_engine)
add_test(NAME zolt_engine_smoke COMMAND zolt_engine_smoke)
