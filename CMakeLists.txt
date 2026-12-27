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

add_library(zQuestie SHARED src/Plugin.cpp src/Picture.cpp src/Ready.cpp src/Test.cpp)
add_dependencies(zQuestie core)
target_link_libraries(zQuestie PRIVATE gothic_api union_api_lib ${CORE_LIB} ntdll userenv ws2_32 bcrypt synchronization)
set_property(SOURCE src/Plugin.cpp APPEND PROPERTY OBJECT_DEPENDS ${CORE_LIB})
target_compile_options(zQuestie PRIVATE /bigobj /W3 /wd4005 /wd4996 /utf-8)
target_compile_definitions(zQuestie PRIVATE _CRT_SECURE_NO_WARNINGS)
