cmake_minimum_required(VERSION 3.21)
set(CMAKE_POLICY_VERSION_MINIMUM 3.5)
project(zQuestie CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")

set(GENERATE_UNION_API_LIB ON CACHE BOOL "" FORCE)
# one build for each engine: -DENGINE=G2A (Gothic II Night of the Raven, Archolos) or -DENGINE=G1 (Gothic I)
set(ENGINE G2A CACHE STRING "G2A or G1")
set(GOTHIC_API_${ENGINE} ON CACHE BOOL "" FORCE)
add_subdirectory(deps/union-api)
add_subdirectory(deps/gothic-api)

# everything that does not need the engine is written in Rust: rustup target add i686-pc-windows-msvc
set(CORE ${CMAKE_CURRENT_SOURCE_DIR}/core)
set(CORE_LIB ${CORE}/target/i686-pc-windows-msvc/release/questie_core.lib)
file(GLOB CORE_FILES CONFIGURE_DEPENDS ${CORE}/src/*.rs ${CORE}/web/*.tsv ${CORE}/icons.txt ${CORE}/Cargo.toml)
add_custom_command(OUTPUT ${CORE_LIB} COMMAND cargo build --release --lib --target i686-pc-windows-msvc
  WORKING_DIRECTORY ${CORE} DEPENDS ${CORE_FILES} COMMENT "Rust core" VERBATIM)
add_custom_target(core DEPENDS ${CORE_LIB})

add_library(zQuestie SHARED src/Plugin.cpp src/Picture.cpp src/Ready.cpp src/Script.cpp src/Relief.cpp src/Chart.cpp src/Around.cpp src/Wheel.cpp src/Sound.cpp src/Tones.cpp src/Test.cpp)
add_dependencies(zQuestie core)
target_link_libraries(zQuestie PRIVATE gothic_api union_api_lib ${CORE_LIB} ntdll userenv ws2_32 bcrypt synchronization winmm)
set_property(SOURCE src/Plugin.cpp APPEND PROPERTY OBJECT_DEPENDS ${CORE_LIB})
# The same warnings in all plugins, and none about the headers of Union (4740: their assembler). 4456 to 4459: a short name may hide another one.
# cargo xtask build --strict makes errors of them
option(STRICT "warnings are errors" OFF)
target_compile_options(zQuestie PRIVATE /bigobj /W4 /wd4996 /wd4740 /wd4456 /wd4457 /wd4458 /wd4459 /utf-8 /external:I${CMAKE_CURRENT_SOURCE_DIR}/deps /external:W0 $<$<BOOL:${STRICT}>:/WX>)

# the sounds alone, without the game: tones <folder> checks them and writes them down
add_executable(tones EXCLUDE_FROM_ALL tests/check-tones.cpp src/Tones.cpp)
target_compile_options(tones PRIVATE /W3 /utf-8)
# the ground of the small map alone
add_executable(relief EXCLUDE_FROM_ALL tests/check-relief.cpp src/Relief.cpp)
target_compile_options(relief PRIVATE /W3 /utf-8)
# who gets a mark, with the scripts of a game alone
add_executable(marks EXCLUDE_FROM_ALL tests/check-marks.cpp src/Script.cpp)
target_compile_options(marks PRIVATE /W3 /utf-8)
target_compile_definitions(zQuestie PRIVATE _CRT_SECURE_NO_WARNINGS)
