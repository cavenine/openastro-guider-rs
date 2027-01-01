#!/usr/bin/env bash
set -euo pipefail
if (( $# > 1 )) || [[ $# == 1 && $1 != --simulator && $1 != --bridge-simulator ]]; then
    echo "usage: bash verification/fixtures/ara/run.sh [--simulator | --bridge-simulator]" >&2
    exit 2
fi
cd "$(dirname "$0")/../../.."
revision=733f3ecbdab52ac82c9d45f5652af183b8b22a9d
mkdir -p target/ara-probe
work=$(mktemp -d "$PWD/target/ara-probe/run.XXXXXXXX")
trap 'rm -r "$work"' EXIT
mkdir "$work/ara" "$work/probe"
git -C ../openastro-ara archive "$revision" -- \
    scripts/build-astrometry-natives.sh VERSION LICENSE.txt CommonAssemblyInfo.cs Directory.Build.{props,targets} \
    Directory.Packages.props global.json .editorconfig \
    OpenAstroAra.{Core,Profile,Image,Stretch,Astrometry,Equipment} | tar -x -C "$work/ara"
for lib in erfa supernovas; do
    commit=$(git -C ../openastro-ara rev-parse "$revision:third_party/$lib")
    mkdir -p "$work/ara/third_party/$lib"
    git -C "../openastro-ara/third_party/$lib" archive "$commit" | tar -x -C "$work/ara/third_party/$lib"
done
cp "$work/ara/global.json" "$work/"
cp verification/fixtures/ara/{Probe.csproj,Program.cs} "$work/probe/"
daemon="$PWD/target/debug/guider-daemon"
frames="$PWD/verification/fixtures/session/frames.txt"
cd "$work/probe"
dotnet build -c Release -p:GeneratePackageOnBuild=false -p:NuGetAudit=false \
    -p:RestoreSources="$work" -p:EnableSourceLink=false
if [[ ${1:-} == --bridge-simulator ]]; then
    dotnet bin/Release/net10.0/Probe.dll "$daemon" --bridge-simulator
    exit
fi
dotnet bin/Release/net10.0/Probe.dll "$daemon"
dotnet bin/Release/net10.0/Probe.dll "$daemon" "$frames"
if [[ ${1:-} == --simulator ]]; then
    dotnet bin/Release/net10.0/Probe.dll "$daemon" --simulator
fi
