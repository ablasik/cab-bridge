# Links the firmware in Rust with the Pico SDK. Started by `cargo tool firmware`.
cmake_minimum_required(VERSION 3.20)
include($ENV{PICO_SDK_PATH}/pico_sdk_init.cmake)
project(dragon-bridge C CXX ASM)
pico_sdk_init()

set(RUST_TARGET thumbv8m.main-none-eabi)
set(RUST_LIB ${CMAKE_BINARY_DIR}/cargo/${RUST_TARGET}/release/libdragon_bridge_pico.a)
set(WRAPPERS ${CMAKE_BINARY_DIR}/wrappers.c)

# What the firmware uses of the SDK.
add_library(sdk INTERFACE)
target_include_directories(sdk INTERFACE ${CMAKE_CURRENT_LIST_DIR})
target_link_libraries(sdk INTERFACE pico_stdlib pico_multicore pico_rand pico_unique_id hardware_adc hardware_dma hardware_flash
    hardware_i2c hardware_pwm hardware_spi hardware_uart hardware_watchdog tinyusb_device)
if (PICO_CYW43_SUPPORTED)
    # The network code is in Rust: the driver only carries frames, whenever core 0 asks it to.
    target_link_libraries(sdk INTERFACE pico_cyw43_arch_poll)
    target_compile_definitions(sdk INTERFACE CYW43_LWIP=0)
    set(FEATURES --features radio)
endif()

add_executable(firmware ${WRAPPERS})
target_include_directories(firmware PRIVATE ${CMAKE_CURRENT_LIST_DIR})
target_link_libraries(firmware sdk ${RUST_LIB})
pico_enable_stdio_uart(firmware 0)
pico_enable_stdio_usb(firmware 0)
pico_add_extra_outputs(firmware)

# The flags of the SDK for bindgen, and where the C library of the compiler has its headers.
execute_process(COMMAND ${CMAKE_C_COMPILER} -print-sysroot OUTPUT_VARIABLE SYSROOT OUTPUT_STRIP_TRAILING_WHITESPACE)
if (NOT SYSROOT)
    get_filename_component(SYSROOT ${CMAKE_C_COMPILER} DIRECTORY)
    set(SYSROOT ${SYSROOT}/../arm-none-eabi)
endif()
set(INCLUDES $<TARGET_PROPERTY:firmware,INCLUDE_DIRECTORIES>)
set(DEFINES $<TARGET_PROPERTY:firmware,COMPILE_DEFINITIONS>)
file(GENERATE OUTPUT ${CMAKE_BINARY_DIR}/clang-args.txt CONTENT "--target=thumbv8m.main-none-eabi\n-mcpu=cortex-m33\n-mfloat-abi=softfp\n-isystem${SYSROOT}/include\n-I$<JOIN:${INCLUDES},\n-I>\n-D$<JOIN:${DEFINES},\n-D>\n")
set(CARGO_ENV ${CMAKE_COMMAND} -E env PICO_CLANG_ARGS=${CMAKE_BINARY_DIR}/clang-args.txt "RUSTFLAGS=$ENV{RUSTFLAGS} -Ctarget-cpu=cortex-m33")
set(CARGO_ARGS --release --locked --target ${RUST_TARGET} --target-dir ${CMAKE_BINARY_DIR}/cargo ${FEATURES})
# Cargo itself knows best what has changed.
add_custom_target(rust
    BYPRODUCTS ${RUST_LIB} ${WRAPPERS}
    COMMAND ${CARGO_ENV} PICO_WRAPPERS=${WRAPPERS} cargo build ${CARGO_ARGS}
    WORKING_DIRECTORY ${CMAKE_CURRENT_LIST_DIR}
    VERBATIM)
add_dependencies(firmware rust)
set_property(TARGET firmware APPEND PROPERTY LINK_DEPENDS ${RUST_LIB})

# ninja clippy: the same flags, but its own wrappers, so that the next build is not disturbed.
add_custom_target(clippy
    COMMAND ${CARGO_ENV} PICO_WRAPPERS=${CMAKE_BINARY_DIR}/clippy.c cargo clippy ${CARGO_ARGS} -- -D warnings
    WORKING_DIRECTORY ${CMAKE_CURRENT_LIST_DIR}
    VERBATIM)
