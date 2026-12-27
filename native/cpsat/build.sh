#!/usr/bin/env bash
# Linux build host. Pass Android ABI or 'host' and an empty build directory.
set -euo pipefail
abi=$1
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$2"
cd "$2"
out=$PWD
get() { curl --retry 4 -fsSL --proto '=https' --proto-redir '=https' "$1" -o "$2"; }
get https://github.com/protocolbuffers/protobuf/releases/download/v31.1/protoc-31.1-linux-x86_64.zip protoc.zip
unzip -qo protoc.zip
get https://codeload.github.com/google/or-tools/tar.gz/0d60e8afe450ec817f510aae965ab8898310cb41 or.tar.gz
mkdir src
tar xzf or.tar.gz -C src --strip-components=1
get https://sourceware.org/pub/bzip2/bzip2-1.0.8.tar.gz bz.tar.gz
echo 'ab5a03176ee106d3f0fa90e381da478ddae405918153cca248e682cd0c4a2269  bz.tar.gz' | sha256sum -c -
mkdir src/bzip
tar xzf bz.tar.gz -C src/bzip --strip-components=1
cp "$here/bridge.cc" src/
cd src
# Only CP-SAT and its dependencies are linked. No network calls in the app.
test -d /usr/include/eigen3
sed -i '/^ constraint_solver$/d; /^ scheduling$/d; /^ xpress$/d; /^ bop$/d' cmake/cpp.cmake
sed -i 's/BUILD_SHARED_LIBS ON/BUILD_SHARED_LIBS OFF/g' cmake/dependencies/CMakeLists.txt
sed -i '/^include(system_deps)/i add_library(Eigen3::Eigen INTERFACE IMPORTED)\nset_target_properties(Eigen3::Eigen PROPERTIES INTERFACE_INCLUDE_DIRECTORIES /usr/include/eigen3)\nadd_library(bz STATIC bzip/blocksort.c bzip/huffman.c bzip/crctable.c bzip/randtable.c bzip/compress.c bzip/decompress.c bzip/bzlib.c)\ntarget_include_directories(bz PUBLIC $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/bzip>)\nadd_library(BZip2::BZip2 ALIAS bz)\ninstall(TARGETS bz EXPORT OrToolsTargets)' CMakeLists.txt
cat >> CMakeLists.txt <<'CMAKE'

add_library(jadwali_cpsat SHARED bridge.cc)
target_link_libraries(jadwali_cpsat PRIVATE ortools)
target_link_options(jadwali_cpsat PRIVATE -Wl,--exclude-libs,ALL -Wl,--gc-sections -Wl,-z,max-page-size=16384 -Wl,--no-undefined -s)
if(ANDROID)
 target_link_libraries(jadwali_cpsat PRIVATE log)
endif()
CMAKE
flags=()
if [[ "$abi" != host ]]; then
  flags+=("-DCMAKE_TOOLCHAIN_FILE=$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" "-DANDROID_ABI=$abi" -DANDROID_PLATFORM=29 -DANDROID_STL=c++_static -DANDROID_SUPPORT_FLEXIBLE_PAGE_SIZES=ON)
else
  export CC=clang CXX=clang++
fi
if command -v ccache >/dev/null; then flags+=(-DCMAKE_CXX_COMPILER_LAUNCHER=ccache); fi
cmake -S . -B ../build -GNinja "${flags[@]}" -DCMAKE_POLICY_VERSION_MINIMUM=3.10 \
 -Wno-dev -DCMAKE_BUILD_TYPE=Release -DCMAKE_CXX_FLAGS_RELEASE="-O1 -DNDEBUG -ffunction-sections -fdata-sections -w" \
 -DCMAKE_POSITION_INDEPENDENT_CODE=ON -DCMAKE_SKIP_INSTALL_RULES=ON -DBUILD_SHARED_LIBS=OFF \
 -DBUILD_TESTING=OFF -DBUILD_SAMPLES=OFF -DBUILD_EXAMPLES=OFF -DBUILD_FLATZINC=OFF -DBUILD_MATH_OPT=OFF \
 -DBUILD_absl=ON -DBUILD_Protobuf=ON -DBUILD_re2=ON -DOR_TOOLS_PROTOC_EXECUTABLE="$out/bin/protoc" \
 -DUSE_COINOR=OFF -DUSE_HIGHS=OFF -DUSE_SCIP=OFF -DUSE_GUROBI=OFF -DUSE_XPRESS=OFF -DUSE_PDLP=OFF -DUSE_BOP=OFF
cd ..
ninja -C build -j4 -k 10 jadwali_cpsat > build.log 2>&1 || { grep -A3 -E 'error:|FAILED:|fatal:|undefined' build.log | cut -c1-360 | tail -100; tail -8 build.log | cut -c1-360; exit 1; }
mkdir -p dist/licenses
cp "$(find build -name 'libjadwali_cpsat.so' -print -quit)" dist/
cp src/LICENSE dist/licenses/OR-Tools.txt
if test -f src/NOTICE; then cp src/NOTICE dist/licenses/OR-Tools-NOTICE.txt; fi
cp /usr/share/doc/libeigen3-dev/copyright dist/licenses/Eigen.txt
cp src/bzip/LICENSE dist/licenses/bzip2.txt
for p in absl re2 protobuf; do cp "build/_deps/$p-src/LICENSE" "dist/licenses/$p.txt"; done
ls -lh dist/
sha256sum dist/libjadwali_cpsat.so
readelf -d dist/libjadwali_cpsat.so | grep NEEDED
if readelf -d dist/libjadwali_cpsat.so | grep -E 'NEEDED.*(absl|utf8|re2|protobuf|ortools|c\+\+_shared)'; then
  echo "A non-system dependency was linked dynamically" >&2
  exit 1
fi
readelf -Ws dist/libjadwali_cpsat.so | grep jadwali_cp
