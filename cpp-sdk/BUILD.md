# C++ demo build guide

`cpp-sdk` is a small C++17 command-line program that prints a message, encodes and
decodes base64 and runs `ping`. It has no third-party dependencies and does not use
the Office SDK. Run it with `--help` to see its options.

It builds on Linux, macOS (universal binary for x86_64 and ARM64) and Windows.
CI does not build it.

## Build Systems

The project supports two build systems:

1. **Make** - Platform-specific Makefiles with automatic detection
2. **CMake** - 3.15 or newer

## Quick Start

### Linux/macOS
```bash
# Simple build for current platform
make

# Or use the build script
./build.sh

# CMake build
./build.sh --cmake
```

### Windows
```cmd
# Simple build
mingw32-make

# Or use the build script
build.bat

# CMake build
build.bat --cmake
```

## Build Options

### Using Make

```bash
# Platform detection (automatic)
make                    # Build for current platform
make platform-detect   # Show detected platform info

# Specific platforms
make linux             # Build for Linux
make macos             # Build for macOS (Universal Binary)
make windows           # Build for Windows

# Utility targets
make clean             # Clean build files
make rebuild           # Clean and build
make run               # Run with default message
make ping              # Test ping functionality
make platform-info    # Show runtime platform info
make help              # Show available targets
```

### Using CMake

```bash
# Configure and build
mkdir build && cd build
cmake ..
cmake --build .

# Specify build type
cmake -DCMAKE_BUILD_TYPE=Release ..

# Windows with MinGW
cmake -G "MinGW Makefiles" ..
```

### Using Build Scripts

#### Linux/macOS (build.sh)
```bash
# Basic usage
./build.sh                          # Build with Make
./build.sh --cmake                  # Debug build with CMake
./build.sh --cmake --release        # Release build with CMake
./build.sh --clean --test           # Clean build, then run --platform and --ping

# Help
./build.sh --help
```

`--release` only affects CMake builds. The Makefiles always use `-O2`.

#### Windows (build.bat)
```cmd
REM Basic usage
build.bat                           REM Build with Make
build.bat --cmake                   REM Debug build with CMake
build.bat --cmake --release         REM Release build with CMake
build.bat --clean --test            REM Clean build, then run --platform and --ping

REM Help
build.bat --help
```

## Prerequisites

### Linux
```bash
# Ubuntu/Debian
sudo apt-get update
sudo apt-get install build-essential cmake
```

### macOS
```bash
# Install Xcode Command Line Tools
xcode-select --install

# Install CMake (optional)
brew install cmake
```

### Windows

**Option 1: MSYS2 (Recommended)**
```bash
# Install MSYS2 from https://www.msys2.org/
# In MSYS2 terminal:
pacman -S base-devel mingw-w64-x86_64-toolchain
pacman -S mingw-w64-x86_64-cmake  # For CMake support
```

**Option 2: Visual Studio**
- Install Visual Studio 2019/2022 with C++ tools
- Use CMake with Visual Studio generator

## Output Files

### Make Build System
- **Linux**: `build/cpp-sdk-linux`
- **macOS**: `build/cpp-sdk-macos` (Universal Binary)
- **Windows**: `build/cpp-sdk-windows.exe`

### CMake Build System
- `build/bin/cpp-sdk-Linux`, `build/bin/cpp-sdk-macOS` or `build/bin/cpp-sdk-Windows.exe`

## Cross-Compilation

The `cross-linux` and `cross-windows` targets, and the matching `build.sh`
options, set a `CXX` environment variable. The Makefiles assign `CXX` themselves,
so the variable has no effect and these targets currently build with the host
compiler. Build on the target platform instead.

## Testing

### Functional Tests
```bash
make platform-info     # Print the detected platform
make ping              # Ping 1.1.1.1, needs network access
make run-custom        # Print a custom message
make test-encode       # Encode base64
make test-decode       # Decode base64
make app-help          # Show the program's options
```

There is no automated test suite, and `ctest` finds no tests. `test-encode` and
`test-decode` exist only in the Linux Makefile.

## Troubleshooting

### Common Issues

**Make not found (Windows)**
- Install MSYS2 or use `mingw32-make` instead of `make`

**CMake not found**
- Install CMake from https://cmake.org/download/

**Permission denied (Unix)**
- Make build script executable: `chmod +x build.sh`

### Platform-Specific Notes

**Linux**
- Uses `ping -c 1` for network tests

**macOS**
- Builds Universal Binaries (Intel + Apple Silicon)
- Uses `ping -c 1` for network tests
- `make -f Makefile.macos bundle` creates an `.app` bundle

**Windows**
- Uses `ping -n 1` for network tests
- Requires MinGW or Visual Studio
- MinGW builds link the GCC and C++ runtimes statically

## Advanced Configuration

### CMake Options
```bash
# Custom install prefix
cmake -DCMAKE_INSTALL_PREFIX=/usr/local ..

# Debug symbols in release
cmake -DCMAKE_BUILD_TYPE=RelWithDebInfo ..
```

### Make Variables
```bash
# Custom compiler
make CXX=clang++

# Custom flags (replaces the defaults, so keep the language standard)
make CXXFLAGS="-std=c++17 -O3 -march=native"
```
