#!/usr/bin/env python3
"""Build the app of `canoa new --template swift --ios` in Xcode, and measure what PRJ2 leaves to step M6.

The Xcode project has the settings of the six steps that `canoa new` prints. The log is the evidence: the first
build of a fresh clone, the order of the Run Script phase and of the package, and a build after each kind of change.
  python3 -B ci/test_xcode.py <canoa>
"""
import os
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile

APP = 'Hello'
AGAIN = 'canoa changed Sources/AppCore/Generated during this build. Build again.'


def project():
    """The `project.pbxproj` of the app, as an XML property list. Xcode reads both forms."""
    objects = {}

    def add(isa, **fields):
        key = f'{len(objects) + 1:024X}'
        objects[key] = {'isa': isa, **fields}
        return key

    def configurations(settings):
        return add('XCConfigurationList', defaultConfigurationName='Release', defaultConfigurationIsVisible='0',
                   buildConfigurations=[add('XCBuildConfiguration', name=name, buildSettings={**settings, **more})
                                        for name, more in [('Debug', {'ONLY_ACTIVE_ARCH': 'YES', 'SWIFT_OPTIMIZATION_LEVEL': '-Onone'}),
                                                           ('Release', {})]])

    sources = [add('PBXFileReference', lastKnownFileType='sourcecode.swift', path=f'../{name}', name=name, sourceTree='SOURCE_ROOT')
               for name in [f'{APP}App.swift', 'ContentView.swift']]
    product = add('PBXFileReference', explicitFileType='wrapper.application', includeInIndex='0', path=f'{APP}.app',
                  sourceTree='BUILT_PRODUCTS_DIR')
    products = add('PBXGroup', name='Products', children=[product], sourceTree='<group>')
    package = add('XCLocalSwiftPackageReference', relativePath='../..')
    library = add('XCSwiftPackageProductDependency', productName='AppCore')
    phase = {'buildActionMask': '2147483647', 'runOnlyForDeploymentPostprocessing': '0'}
    script = add('PBXShellScriptBuildPhase', name='Canoa', alwaysOutOfDate='1', files=[], inputPaths=[], outputPaths=[],
                 shellPath='/bin/sh', shellScript='"$SRCROOT/../canoa-xcode.sh"\n', **phase)
    compile_phase = add('PBXSourcesBuildPhase', files=[add('PBXBuildFile', fileRef=source) for source in sources], **phase)
    link = add('PBXFrameworksBuildPhase', files=[add('PBXBuildFile', productRef=library)], **phase)
    target = add('PBXNativeTarget', name=APP, productName=APP, productReference=product, dependencies=[], buildRules=[],
                 productType='com.apple.product-type.application', packageProductDependencies=[library],
                 buildPhases=[script, compile_phase, link],
                 buildConfigurationList=configurations({
                     'PRODUCT_NAME': '$(TARGET_NAME)', 'PRODUCT_BUNDLE_IDENTIFIER': 'org.example.hello',
                     'GENERATE_INFOPLIST_FILE': 'YES', 'ENABLE_USER_SCRIPT_SANDBOXING': 'NO', 'SWIFT_VERSION': '6.0',
                     'SDKROOT': 'iphoneos', 'IPHONEOS_DEPLOYMENT_TARGET': '18.0', 'TARGETED_DEVICE_FAMILY': '1,2'}))
    root = add('PBXProject', attributes={}, buildConfigurationList=configurations({}), developmentRegion='en',
               knownRegions=['en', 'Base'], mainGroup=add('PBXGroup', children=[*sources, products], sourceTree='<group>'),
               productRefGroup=products, projectDirPath='', projectRoot='', packageReferences=[package], targets=[target],
               preferredProjectObjectVersion='77')
    return plistlib.dumps({'archiveVersion': '1', 'classes': {}, 'objectVersion': '77', 'objects': objects, 'rootObject': root})


def main(binary):
    with tempfile.TemporaryDirectory(prefix='canoa-xcode-') as folder:
        root = Path(folder).resolve()
        package = root / 'hello'
        problems = []  # A machine with Xcode is rare in CI, so one run reports every step.

        def canoa(*arguments, cwd=package):
            print('+ canoa', *arguments, flush=True)
            subprocess.run([binary, *arguments], cwd=cwd, check=True)

        def change(path, old, new):
            path = package / path
            text = path.read_text()
            assert text.count(old) == 1, (path, old)
            path.write_text(text.replace(old, new))

        def xcode(step, passes, says=None, data='build'):
            """One build. Prints its result and the order of the phase and of the two compilations."""
            print(f'== {step}', flush=True)
            result = subprocess.run(
                ['xcodebuild', '-project', str(package / f'App/{APP}/{APP}.xcodeproj'), '-scheme', APP, '-configuration', 'Debug',
                 '-destination', 'generic/platform=iOS Simulator', '-derivedDataPath', str(root / data),
                 'ARCHS=arm64', 'CODE_SIGNING_ALLOWED=NO', f'CANOA_BINARY={binary}', 'build'],
                stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=900)
            seen = []
            for line in result.stdout.splitlines():
                part = ('script' if line.startswith('PhaseScriptExecution Canoa') else
                        f'compile {line.split("(in target ")[1].split()[0].strip(chr(39))}'
                        if line.startswith('SwiftDriver ') and '(in target ' in line and 'Compilation' not in line else None)
                if part and part not in seen:
                    seen.append(part)
            print(f'   status {result.returncode}; order: {", ".join(seen) or "nothing ran"}', flush=True)
            good = (result.returncode == 0) == passes and (says is None or says in result.stdout)
            if not good:
                print(result.stdout[-20000:], flush=True)
                problems.append(step)
            return seen

        subprocess.run(['xcodebuild', '-version'], check=True)
        canoa('new', 'hello', '--template', 'swift', '--ios', cwd=root)
        folder = package / f'App/{APP}/{APP}.xcodeproj'
        folder.mkdir(parents=True)
        (folder / 'project.pbxproj').write_bytes(project())
        generated = package / 'Sources/AppCore/Generated'
        greet, view = 'Sources/AppCore/canoa/greet.cn', 'App/ContentView.swift'

        assert not generated.exists()
        xcode('the first build of a fresh clone, with no generated file', passes=False)
        if not generated.exists():
            canoa('build', '--target', 'swift', '--debug')
        order = xcode('the first build after canoa build', passes=True)
        if 'script' not in order or 'compile AppCore' not in order:
            problems.append(f'the phase or the package did not run: {order}')
        xcode('a build without a change', passes=True)

        change(greet, '`Hello, ${name}!`', '`Good day, ${name}!`')
        xcode('a change of a body', passes=False, says=AGAIN)
        xcode('the build again', passes=True)
        if 'Good day, ' not in (generated / 'greet.cn.swift').read_text():
            problems.append('the phase did not write the changed body')

        change(greet, 'public fn greet(name: string)', 'public fn greet(name: string, mark: string = "!")')
        change(greet, '${name}!`', '${name}${mark}`')
        change(view, 'greet("iOS")', 'greet("iOS", "?")')
        xcode('a change that the app needs', passes=False, says=AGAIN)
        xcode('the build again', passes=True)

        host = package / 'Sources/AppCore/Host.swift'
        host.write_text('@MainActor public func parting() -> String { farewell() }\n')
        with (package / greet).open('a') as file:
            file.write('\npublic fn farewell(): string {\n  return "Goodbye"\n}\n')
        xcode('a change that a file of the package needs', passes=False)
        # When the phase ran first, it wrote the files; the text of PRJ2 expects that it did not run.
        if 'farewell' not in (generated / 'greet.cn.swift').read_text():
            canoa('build', '--target', 'swift', '--debug')
        xcode('the build after canoa build', passes=True)
        xcode('a clean build', passes=True, data='clean')
        assert not problems, problems
    print('PASS: the app of canoa new builds in Xcode')


if __name__ == '__main__':
    main(os.path.abspath(sys.argv[1]))
