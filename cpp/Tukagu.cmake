# Include this file before target_link_libraries(my_app PRIVATE Tukagu::Core).
include_guard(GLOBAL)
find_program(TUKAGU_CLI NAMES tukagu REQUIRED)
if(APPLE AND CMAKE_SYSTEM_NAME STREQUAL "Darwin")
  set(_tukagu_target universal-apple-darwin)
  set(_tukagu_file libtukagu_core.a)
  set(_tukagu_system "-framework Security" "-framework CoreFoundation" iconv)
elseif(MSVC AND CMAKE_SIZEOF_VOID_P EQUAL 8 AND NOT CMAKE_SYSTEM_PROCESSOR MATCHES "[Aa][Rr][Mm]")
  set(_tukagu_target x86_64-pc-windows-msvc)
  set(_tukagu_file tukagu_core.lib)
  set(_tukagu_system advapi32 bcrypt crypt32 dbghelp iphlpapi kernel32 ncrypt ntdll ole32
      oleaut32 secur32 shell32 user32 userenv ws2_32 windowsapp)
else()
  message(FATAL_ERROR "Tukagu supports macOS and Windows x64 MSVC")
endif()
# Resolve the application's pin even when CMake builds out of tree.
if(NOT DEFINED TUKAGU_PROJECT)
  set(TUKAGU_PROJECT "${CMAKE_CURRENT_SOURCE_DIR}")
endif()
if(NOT EXISTS "${TUKAGU_PROJECT}/tukagu.json")
  message(FATAL_ERROR "Run tukagu setup or set TUKAGU_PROJECT to the app root.")
endif()
set(_tukagu_dir "${CMAKE_CURRENT_BINARY_DIR}/tukagu")
file(MAKE_DIRECTORY "${_tukagu_dir}")
add_custom_target(tukagu_verify_sdk
  COMMAND "${TUKAGU_CLI}" setup "${TUKAGU_PROJECT}" --core-only --offline --abi 3 --target "${_tukagu_target}" --out "${_tukagu_dir}"
  BYPRODUCTS "${_tukagu_dir}/${_tukagu_file}" "${_tukagu_dir}/tukagu.h" "${_tukagu_dir}/ABI.md"
  VERBATIM)
add_library(Tukagu::Core STATIC IMPORTED GLOBAL)
add_dependencies(Tukagu::Core tukagu_verify_sdk)
set_target_properties(Tukagu::Core PROPERTIES
  IMPORTED_LOCATION "${_tukagu_dir}/${_tukagu_file}"
  INTERFACE_INCLUDE_DIRECTORIES "${_tukagu_dir}"
  INTERFACE_LINK_LIBRARIES "${_tukagu_system}")
