import {
  Suspense,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react'
import {
  Canvas,
  useFrame,
  useThree,
} from '@react-three/fiber'
import {
  Html,
  Line,
  Sparkles,
  Stars,
} from '@react-three/drei'
import {
  Bloom,
  EffectComposer,
  Vignette,
} from '@react-three/postprocessing'
import {
  AnimatePresence,
  motion,
} from 'motion/react'
import {
  Activity,
  Bot,
  Check,
  ChevronRight,
  Clock3,
  Database,
  LayoutDashboard,
  MoreHorizontal,
  Network,
  Play,
  Search,
  ServerCog,
  ShieldCheck,
  Workflow,
} from 'lucide-react'
import * as THREE from 'three'

import McpServerManagement from './components/McpServerManagement'
import McpSessionObservability from './components/McpSessionObservability'
import { ExecutionDispatchManagement } from './components/ExecutionDispatchManagement'
import { PolicyApprovalManagement } from './components/PolicyApprovalManagement'
import SplashOverlay from './components/SplashOverlay'
import {
  loadDashboardSnapshot,
  type DashboardSnapshot,
} from './lib/agentgridApi'

type Position = [number, number, number]

type ExperiencePhase =
  | 'network'
  | 'burst'
  | 'handoff'
  | 'clearance'
  | 'logo'
  | 'dashboard'

type AgentNodeProps = {
  position: Position
  index: number
}

type ConnectionBeamProps = {
  destination: Position
  index: number
}

type FlowPacketProps = {
  destination: Position
  phase: number
  reverse?: boolean
}

type CameraRigProps = {
  phase: ExperiencePhase
}

type CentralCoreProps = {
  phase: ExperiencePhase
}

type CoreFragmentsProps = {
  active: boolean
}

type ShockwaveProps = {
  active: boolean
}

type GateFrameProps = {
  position: Position
  label: string
  active: boolean
  passed: boolean
  retract: boolean
  outcomeIndex: number
}

type ClearanceSceneProps = {
  activeOutcome: number
  confirmed: boolean
}

type ClearanceOverlayProps = {
  activeOutcome: number
  confirmed: boolean
}

const AGENT_POSITIONS: Position[] = [
  [-5.3, 2.15, -1.4],
  [-4.2, -1.3, 0.2],
  [-2.4, 3.4, -2.8],
  [0, 4.1, -3.6],
  [2.7, 3.2, -2.6],
  [5.2, 1.7, -1.3],
  [4.3, -1.45, 0.1],
  [0, -3.1, -1.1],
]

const POLICY_OUTCOMES = [
  'DENY',
  'REQUIRE APPROVAL',
  'ALLOW',
]

const POLICY_DETAILS = [
  'Risk path rejected',
  'Human approval path inspected',
  'Read-only policy matched',
]

const clamp01 = (value: number) =>
  THREE.MathUtils.clamp(value, 0, 1)

const easeOutCubic = (value: number) =>
  1 - Math.pow(1 - value, 3)

const easeInCubic = (value: number) =>
  value * value * value

function CameraRig({ phase }: CameraRigProps) {
  const { camera, pointer } = useThree()

  const targetPosition = useMemo(
    () => new THREE.Vector3(),
    [],
  )

  const lookTarget = useMemo(
    () => new THREE.Vector3(),
    [],
  )

  const previousPhase =
    useRef<ExperiencePhase>(phase)

  const phaseStartedAt = useRef(0)

  useFrame((state, delta) => {
    if (previousPhase.current !== phase) {
      previousPhase.current = phase
      phaseStartedAt.current =
        state.clock.elapsedTime
    }

    const elapsed =
      state.clock.elapsedTime -
      phaseStartedAt.current

    if (phase === 'network') {
      targetPosition.set(
        pointer.x * 1.15 +
          Math.sin(
            state.clock.elapsedTime * 0.16,
          ) *
            0.25,
        2.2 +
          pointer.y * 0.5 +
          Math.sin(
            state.clock.elapsedTime * 0.21,
          ) *
            0.15,
        11.8 +
          Math.cos(
            state.clock.elapsedTime * 0.13,
          ) *
            0.25,
      )

      lookTarget.set(0, 0.2, 0)
    }

    if (phase === 'burst') {
      const progress = clamp01(
        elapsed / 1.9,
      )

      const cameraDive =
        easeInCubic(progress)

      targetPosition.set(
        0,
        THREE.MathUtils.lerp(
          2.2,
          0.35,
          cameraDive,
        ),
        THREE.MathUtils.lerp(
          11.8,
          2.1,
          cameraDive,
        ),
      )

      lookTarget.set(0, 0, 0)
    }

    if (phase === 'handoff') {
      const progress = clamp01(
        elapsed / 1.7,
      )

      const revealProgress =
        easeOutCubic(progress)

      targetPosition.set(
        0,
        THREE.MathUtils.lerp(
          0.35,
          0.55,
          revealProgress,
        ),
        THREE.MathUtils.lerp(
          2.2,
          9.8,
          revealProgress,
        ),
      )

      lookTarget.set(
        0,
        0,
        THREE.MathUtils.lerp(
          0,
          -3.7,
          revealProgress,
        ),
      )
    }

    if (phase === 'clearance') {
      targetPosition.set(
        pointer.x * 0.22,
        0.55 + pointer.y * 0.15,
        9.8,
      )

      lookTarget.set(0, 0, -3.7)
    }

    const speed =
      phase === 'burst'
        ? 8
        : phase === 'handoff'
          ? 6
          : 2.5

    const smoothing =
      1 - Math.exp(-delta * speed)

    camera.position.lerp(
      targetPosition,
      smoothing,
    )

    camera.lookAt(lookTarget)
  })

  return null
}

function CentralCore({
  phase,
}: CentralCoreProps) {
  const coreGroup =
    useRef<THREE.Group>(null)

  const innerCore =
    useRef<THREE.Mesh>(null)

  const horizontalRing =
    useRef<THREE.Mesh>(null)

  const diagonalRing =
    useRef<THREE.Mesh>(null)

  const innerMaterial =
    useRef<THREE.MeshStandardMaterial>(null)

  const outerMaterial =
    useRef<THREE.MeshStandardMaterial>(null)

  const previousPhase =
    useRef<ExperiencePhase>(phase)

  const phaseStartedAt = useRef(0)

  useFrame((state, delta) => {
    if (previousPhase.current !== phase) {
      previousPhase.current = phase
      phaseStartedAt.current =
        state.clock.elapsedTime
    }

    const elapsed =
      state.clock.elapsedTime -
      phaseStartedAt.current

    if (coreGroup.current) {
      coreGroup.current.rotation.y +=
        delta *
        (phase === 'burst' ? 1.8 : 0.12)

      coreGroup.current.rotation.x =
        Math.sin(
          state.clock.elapsedTime * 0.24,
        ) * 0.08
    }

    if (innerCore.current) {
      innerCore.current.rotation.x +=
        delta *
        (phase === 'burst' ? 4.2 : 0.35)

      innerCore.current.rotation.y -=
        delta *
        (phase === 'burst' ? 5 : 0.45)
    }

    if (horizontalRing.current) {
      horizontalRing.current.rotation.z +=
        delta *
        (phase === 'burst' ? 5.4 : 0.18)
    }

    if (diagonalRing.current) {
      diagonalRing.current.rotation.z -=
        delta *
        (phase === 'burst' ? 4.6 : 0.14)
    }

    if (phase === 'network') {
      const pulse =
        1 +
        Math.sin(
          state.clock.elapsedTime * 2.4,
        ) *
          0.09

      coreGroup.current?.scale.setScalar(1)

      innerCore.current?.scale.setScalar(
        pulse,
      )

      if (innerMaterial.current) {
        innerMaterial.current.emissiveIntensity =
          4.2

        innerMaterial.current.color.set(
          '#E8E2D5',
        )

        innerMaterial.current.emissive.set(
          '#B7410E',
        )

        innerMaterial.current.opacity = 1
      }

      if (outerMaterial.current) {
        outerMaterial.current.opacity = 0.22
      }
    }

    if (phase === 'burst') {
      const chargeProgress =
        clamp01(elapsed / 0.68)

      const explosionProgress =
        clamp01(
          (elapsed - 0.68) / 1.1,
        )

      const compressedScale =
        THREE.MathUtils.lerp(
          1,
          0.58,
          easeInCubic(chargeProgress),
        )

      const explosionScale =
        THREE.MathUtils.lerp(
          0.58,
          5.5,
          easeOutCubic(
            explosionProgress,
          ),
        )

      const finalScale =
        elapsed < 0.68
          ? compressedScale
          : explosionScale

      coreGroup.current?.scale.setScalar(
        finalScale,
      )

      if (innerCore.current) {
        innerCore.current.scale.setScalar(
          elapsed < 0.68
            ? 1 + chargeProgress * 0.3
            : Math.max(
                0.02,
                1 -
                  explosionProgress * 0.96,
              ),
        )
      }

      if (innerMaterial.current) {
        innerMaterial.current.emissiveIntensity =
          4.2 +
          chargeProgress * 15 +
          explosionProgress * 9

        innerMaterial.current.color.set(
          chargeProgress > 0.55
            ? '#FFF0B8'
            : '#FFD27A',
        )

        innerMaterial.current.emissive.set(
          chargeProgress > 0.55
            ? '#FFD98A'
            : '#FF8A3D',
        )

        innerMaterial.current.opacity =
          1 - explosionProgress
      }

      if (outerMaterial.current) {
        outerMaterial.current.opacity =
          Math.max(
            0,
            0.22 *
              (1 - explosionProgress),
          )
      }
    }
  })

  if (phase === 'clearance') {
    return null
  }

  return (
    <group ref={coreGroup}>
      <mesh>
        <icosahedronGeometry
          args={[1.65, 2]}
        />

        <meshStandardMaterial
          ref={outerMaterial}
          color="#2A1710"
          emissive="#B7410E"
          emissiveIntensity={0.42}
          metalness={0.8}
          roughness={0.28}
          transparent
          opacity={0.22}
          wireframe
        />
      </mesh>

      <mesh rotation={[0.35, 0.5, 0]}>
        <dodecahedronGeometry
          args={[1.18, 1]}
        />

        <meshStandardMaterial
          color="#4A2113"
          emissive="#B7410E"
          emissiveIntensity={0.85}
          metalness={0.85}
          roughness={0.2}
          transparent
          opacity={0.46}
          wireframe
        />
      </mesh>

      <mesh ref={innerCore}>
        <icosahedronGeometry
          args={[0.62, 3]}
        />

        <meshStandardMaterial
          ref={innerMaterial}
          color="#E8E2D5"
          emissive="#B7410E"
          emissiveIntensity={4.2}
          metalness={0.5}
          roughness={0.12}
          transparent
          opacity={1}
          toneMapped={false}
        />
      </mesh>

      <mesh
        ref={horizontalRing}
        rotation={[Math.PI / 2, 0, 0]}
      >
        <torusGeometry
          args={[2.05, 0.025, 12, 160]}
        />

        <meshBasicMaterial
          color="#B7410E"
          transparent
          opacity={0.75}
          toneMapped={false}
        />
      </mesh>

      <mesh
        ref={diagonalRing}
        rotation={[0.8, 0.35, 0.25]}
      >
        <torusGeometry
          args={[2.4, 0.018, 12, 160]}
        />

        <meshBasicMaterial
          color="#E8E2D5"
          transparent
          opacity={0.28}
          toneMapped={false}
        />
      </mesh>

      <pointLight
        color="#FF9A42"
        intensity={
          phase === 'burst' ? 80 : 26
        }
        distance={12}
        decay={2}
      />
    </group>
  )
}

function CoreFragments({
  active,
}: CoreFragmentsProps) {
  const fragmentMesh =
    useRef<THREE.InstancedMesh>(null)

  const startedAt = useRef(-1)

  const dummy = useMemo(
    () => new THREE.Object3D(),
    [],
  )

  const fragmentCount = 74

  const fragments = useMemo(() => {
    const goldenAngle =
      Math.PI * (3 - Math.sqrt(5))

    return Array.from(
      { length: fragmentCount },
      (_, index) => {
        const y =
          1 -
          (index /
            (fragmentCount - 1)) *
            2

        const radius = Math.sqrt(
          1 - y * y,
        )

        const angle =
          goldenAngle * index

        const direction =
          new THREE.Vector3(
            Math.cos(angle) * radius,
            y,
            Math.sin(angle) * radius,
          )

        direction.z +=
          0.5 + (index % 5) * 0.08

        direction.normalize()

        return {
          direction,
          speed:
            0.78 +
            (index % 9) * 0.055,
          size:
            0.05 +
            (index % 7) * 0.009,
          spinX:
            0.8 +
            (index % 6) * 0.22,
          spinY:
            1.1 +
            (index % 8) * 0.18,
        }
      },
    )
  }, [])

  useFrame((state) => {
    if (
      !active ||
      !fragmentMesh.current
    ) {
      return
    }

    if (startedAt.current < 0) {
      startedAt.current =
        state.clock.elapsedTime
    }

    const elapsed =
      state.clock.elapsedTime -
      startedAt.current

    const progress =
      clamp01(elapsed / 1.4)

    const expansion =
      easeOutCubic(progress)

    fragments.forEach(
      (fragment, index) => {
        const distance =
          0.2 +
          expansion *
            9 *
            fragment.speed

        dummy.position
          .copy(fragment.direction)
          .multiplyScalar(distance)

        dummy.position.y +=
          Math.sin(
            index * 1.72 +
              elapsed * 4,
          ) *
          0.12 *
          progress

        dummy.rotation.set(
          elapsed * fragment.spinX,
          elapsed * fragment.spinY,
          index * 0.13 +
            elapsed * 0.8,
        )

        const scale =
          fragment.size *
          THREE.MathUtils.lerp(
            1.8,
            0.2,
            progress,
          )

        dummy.scale.setScalar(scale)
        dummy.updateMatrix()

        fragmentMesh.current?.setMatrixAt(
          index,
          dummy.matrix,
        )
      },
    )

    fragmentMesh.current.instanceMatrix.needsUpdate =
      true
  })

  if (!active) {
    return null
  }

  return (
    <instancedMesh
      ref={fragmentMesh}
      args={[
        undefined,
        undefined,
        fragmentCount,
      ]}
      frustumCulled={false}
    >
      <tetrahedronGeometry args={[1, 0]} />

      <meshStandardMaterial
        color="#FFD27A"
        emissive="#FF7A1A"
        emissiveIntensity={8}
        metalness={0.3}
        roughness={0.12}
        transparent
        opacity={0.95}
        toneMapped={false}
      />
    </instancedMesh>
  )
}

function Shockwave({
  active,
}: ShockwaveProps) {
  const ring =
    useRef<THREE.Mesh>(null)

  const ringMaterial =
    useRef<THREE.MeshBasicMaterial>(null)

  const sphere =
    useRef<THREE.Mesh>(null)

  const sphereMaterial =
    useRef<THREE.MeshBasicMaterial>(null)

  const startedAt = useRef(-1)

  useFrame((state) => {
    if (!active) {
      return
    }

    if (startedAt.current < 0) {
      startedAt.current =
        state.clock.elapsedTime
    }

    const elapsed =
      state.clock.elapsedTime -
      startedAt.current

    const progress =
      clamp01(
        (elapsed - 0.58) / 1.18,
      )

    const expansion =
      easeOutCubic(progress)

    if (ring.current) {
      ring.current.scale.setScalar(
        THREE.MathUtils.lerp(
          0.3,
          8.5,
          expansion,
        ),
      )
    }

    if (ringMaterial.current) {
      ringMaterial.current.opacity =
        progress <= 0
          ? 0
          : 0.9 * (1 - progress)
    }

    if (sphere.current) {
      sphere.current.scale.setScalar(
        THREE.MathUtils.lerp(
          0.4,
          7,
          expansion,
        ),
      )
    }

    if (sphereMaterial.current) {
      sphereMaterial.current.opacity =
        progress <= 0
          ? 0
          : 0.2 * (1 - progress)
    }
  })

  if (!active) {
    return null
  }

  return (
    <group>
      <mesh ref={ring}>
        <torusGeometry
          args={[1, 0.026, 16, 220]}
        />

        <meshBasicMaterial
          ref={ringMaterial}
          color="#FFD27A"
          transparent
          opacity={0}
          blending={
            THREE.AdditiveBlending
          }
          depthWrite={false}
          toneMapped={false}
        />
      </mesh>

      <mesh ref={sphere}>
        <sphereGeometry
          args={[1, 40, 40]}
        />

        <meshBasicMaterial
          ref={sphereMaterial}
          color="#FF8A3D"
          transparent
          opacity={0}
          side={THREE.BackSide}
          blending={
            THREE.AdditiveBlending
          }
          depthWrite={false}
          toneMapped={false}
        />
      </mesh>
    </group>
  )
}

function AgentNode({
  position,
  index,
}: AgentNodeProps) {
  const group =
    useRef<THREE.Group>(null)

  const ring =
    useRef<THREE.Mesh>(null)

  useFrame((state, delta) => {
    const elapsed =
      state.clock.elapsedTime

    if (group.current) {
      const pulse =
        1 +
        Math.sin(
          elapsed * 1.8 +
            index * 0.7,
        ) *
          0.07

      group.current.scale.setScalar(
        pulse,
      )

      group.current.rotation.y +=
        delta *
        (0.2 + index * 0.012)
    }

    if (ring.current) {
      ring.current.rotation.z +=
        delta *
        (index % 2 === 0
          ? 0.35
          : -0.35)
    }
  })

  return (
    <group
      ref={group}
      position={position}
    >
      <mesh>
        <icosahedronGeometry
          args={[0.46, 1]}
        />

        <meshStandardMaterial
          color="#21130F"
          emissive="#B7410E"
          emissiveIntensity={0.85}
          metalness={0.72}
          roughness={0.3}
          transparent
          opacity={0.58}
          wireframe
        />
      </mesh>

      <mesh>
        <sphereGeometry
          args={[0.16, 24, 24]}
        />

        <meshStandardMaterial
          color="#E8E2D5"
          emissive="#B7410E"
          emissiveIntensity={3}
          toneMapped={false}
        />
      </mesh>

      <mesh
        ref={ring}
        rotation={[
          Math.PI / 2,
          0,
          index * 0.3,
        ]}
      >
        <torusGeometry
          args={[0.64, 0.012, 8, 80]}
        />

        <meshBasicMaterial
          color="#B7410E"
          transparent
          opacity={0.5}
          toneMapped={false}
        />
      </mesh>

      <pointLight
        color="#B7410E"
        intensity={3}
        distance={2}
        decay={2}
      />
    </group>
  )
}

function FlowPacket({
  destination,
  phase,
  reverse = false,
}: FlowPacketProps) {
  const packet =
    useRef<THREE.Mesh>(null)

  const start = useMemo(
    () =>
      reverse
        ? new THREE.Vector3(
            ...destination,
          )
        : new THREE.Vector3(0, 0, 0),
    [destination, reverse],
  )

  const end = useMemo(
    () =>
      reverse
        ? new THREE.Vector3(0, 0, 0)
        : new THREE.Vector3(
            ...destination,
          ),
    [destination, reverse],
  )

  const currentPosition = useMemo(
    () => new THREE.Vector3(),
    [],
  )

  useFrame((state) => {
    const progress =
      (state.clock.elapsedTime *
        0.22 +
        phase) %
      1

    currentPosition
      .copy(start)
      .lerp(end, progress)

    if (packet.current) {
      packet.current.position.copy(
        currentPosition,
      )

      const pulse =
        0.7 +
        Math.sin(
          progress * Math.PI,
        ) *
          0.8

      packet.current.scale.setScalar(
        pulse,
      )
    }
  })

  return (
    <mesh ref={packet}>
      <sphereGeometry
        args={[0.065, 14, 14]}
      />

      <meshBasicMaterial
        color={
          reverse
            ? '#E8E2D5'
            : '#B7410E'
        }
        toneMapped={false}
      />
    </mesh>
  )
}

function ConnectionBeam({
  destination,
  index,
}: ConnectionBeamProps) {
  const points = useMemo(
    () => [
      new THREE.Vector3(0, 0, 0),
      new THREE.Vector3(
        ...destination,
      ),
    ],
    [destination],
  )

  return (
    <group>
      <Line
        points={points}
        color="#8C3212"
        lineWidth={0.7}
        transparent
        opacity={0.42}
      />

      <FlowPacket
        destination={destination}
        phase={index * 0.12}
      />

      <FlowPacket
        destination={destination}
        phase={
          0.48 + index * 0.08
        }
        reverse
      />
    </group>
  )
}

function NetworkRings() {
  const outerRing =
    useRef<THREE.Mesh>(null)

  const innerRing =
    useRef<THREE.Mesh>(null)

  useFrame((_, delta) => {
    if (outerRing.current) {
      outerRing.current.rotation.z +=
        delta * 0.018

      outerRing.current.rotation.y +=
        delta * 0.01
    }

    if (innerRing.current) {
      innerRing.current.rotation.z -=
        delta * 0.028
    }
  })

  return (
    <group>
      <mesh
        ref={outerRing}
        rotation={[
          Math.PI / 2.7,
          0,
          0,
        ]}
      >
        <torusGeometry
          args={[6.7, 0.012, 6, 240]}
        />

        <meshBasicMaterial
          color="#B7410E"
          transparent
          opacity={0.18}
        />
      </mesh>

      <mesh
        ref={innerRing}
        rotation={[
          Math.PI / 2.2,
          0.25,
          0,
        ]}
      >
        <torusGeometry
          args={[5.25, 0.01, 6, 220]}
        />

        <meshBasicMaterial
          color="#E8E2D5"
          transparent
          opacity={0.1}
        />
      </mesh>
    </group>
  )
}

function NetworkScene({
  phase,
}: {
  phase: ExperiencePhase
}) {
  return (
    <>
      <NetworkRings />

      <CentralCore phase={phase} />

      <CoreFragments
        active={phase === 'burst'}
      />

      <Shockwave
        active={phase === 'burst'}
      />

      {AGENT_POSITIONS.map(
        (position, index) => (
          <group key={`agent-${index}`}>
            <ConnectionBeam
              destination={position}
              index={index}
            />

            <AgentNode
              position={position}
              index={index}
            />
          </group>
        ),
      )}

      <gridHelper
        args={[
          42,
          42,
          '#6A2A14',
          '#251814',
        ]}
        position={[0, -3.55, 0]}
      />

      <mesh
        position={[0, -3.6, 0]}
        rotation={[
          -Math.PI / 2,
          0,
          0,
        ]}
      >
        <planeGeometry
          args={[42, 42]}
        />

        <meshStandardMaterial
          color="#090706"
          metalness={0.65}
          roughness={0.8}
          transparent
          opacity={0.74}
        />
      </mesh>
    </>
  )
}

/* ------------------------------------------------ */
/* POLICY CHAMBER                                   */
/* ------------------------------------------------ */

function ClearanceTunnel() {
  const ringRefs =
    useRef<Array<THREE.Mesh | null>>(
      [],
    )

  const rings = useMemo(
    () =>
      Array.from(
        { length: 5 },
        (_, index) => ({
          index,
          offset: index * 2.15,
        }),
      ),
    [],
  )

  useFrame((state) => {
    ringRefs.current.forEach(
      (ring, index) => {
        if (!ring) {
          return
        }

        const travel =
          (state.clock.elapsedTime *
            0.42 +
            index * 2.15) %
          10.75

        ring.position.z =
          -13.2 + travel

        ring.rotation.z =
          state.clock.elapsedTime *
            (index % 2 === 0
              ? 0.025
              : -0.018) +
          index * 0.2
      },
    )
  })

  return (
    <group>
      {rings.map(
        ({ index, offset }) => (
          <mesh
            key={offset}
            ref={(element) => {
              ringRefs.current[index] =
                element
            }}
            position={[
              0,
              0,
              -13 + offset,
            ]}
          >
            <torusGeometry
              args={[
                3.25,
                index === 2
                  ? 0.022
                  : 0.01,
                10,
                140,
              ]}
            />

            <meshBasicMaterial
              color={
                index === 2
                  ? '#A43A11'
                  : '#67301E'
              }
              transparent
              opacity={
                index === 2
                  ? 0.24
                  : 0.1
              }
              depthWrite={false}
              toneMapped={false}
            />
          </mesh>
        ),
      )}
    </group>
  )
}

function GateScanner({
  active,
}: {
  active: boolean
}) {
  const scanner =
    useRef<THREE.Mesh>(null)

  const material =
    useRef<THREE.MeshBasicMaterial>(null)

  useFrame((state) => {
    if (!scanner.current) {
      return
    }

    const progress =
      (state.clock.elapsedTime * 0.55) %
      1

    scanner.current.position.y =
      THREE.MathUtils.lerp(
        -1.35,
        1.35,
        progress,
      )

    if (material.current) {
      material.current.opacity =
        active
          ? 0.18 +
            Math.sin(progress * Math.PI) *
              0.34
          : 0
    }
  })

  return (
    <mesh
      ref={scanner}
      position={[0, -1.35, 0.06]}
    >
      <planeGeometry args={[2, 0.035]} />

      <meshBasicMaterial
        ref={material}
        color="#FFD27A"
        transparent
        opacity={0}
        blending={THREE.AdditiveBlending}
        depthWrite={false}
        toneMapped={false}
      />
    </mesh>
  )
}

function GateFrame({
  position,
  label,
  active,
  passed,
  retract,
  outcomeIndex,
}: GateFrameProps) {
  const group =
    useRef<THREE.Group>(null)

  const frameMaterial = useMemo(
    () =>
      new THREE.MeshStandardMaterial({
        color: '#4A2418',
        emissive: '#B7410E',
        emissiveIntensity: 0.4,
        metalness: 0.65,
        roughness: 0.26,
        transparent: true,
        opacity: 0.42,
      }),
    [],
  )

  useEffect(() => {
    return () => {
      frameMaterial.dispose()
    }
  }, [frameMaterial])

  useFrame((state, delta) => {
    if (!group.current) {
      return
    }

    const activeScale = active
      ? 1 +
        Math.sin(
          state.clock.elapsedTime * 3.2,
        ) *
          0.018
      : 1

    const targetX =
      retract && outcomeIndex !== 2
        ? position[0] * 1.55
        : position[0]

    const targetScale =
      retract && outcomeIndex !== 2
        ? 0.82
        : activeScale

    const smoothing =
      1 - Math.exp(-delta * 4)

    group.current.position.x =
      THREE.MathUtils.lerp(
        group.current.position.x,
        targetX,
        smoothing,
      )

    group.current.position.y =
      position[1] +
      Math.sin(
        state.clock.elapsedTime *
          0.7 +
          outcomeIndex,
      ) *
        0.035

    group.current.scale.setScalar(
      THREE.MathUtils.lerp(
        group.current.scale.x,
        targetScale,
        smoothing,
      ),
    )

    const targetOpacity =
      retract && outcomeIndex !== 2
        ? 0.06
        : active
          ? 0.88
          : passed
            ? 0.16
            : 0.32

    frameMaterial.opacity =
      THREE.MathUtils.lerp(
        frameMaterial.opacity,
        targetOpacity,
        smoothing,
      )

    frameMaterial.emissiveIntensity =
      THREE.MathUtils.lerp(
        frameMaterial.emissiveIntensity,
        active
          ? outcomeIndex === 2
            ? 4.8
            : 1.8
          : 0.32,
        smoothing,
      )

    frameMaterial.color.set(
      active
        ? outcomeIndex === 2
          ? '#F36822'
          : '#9A3A18'
        : '#43241A',
    )

    frameMaterial.emissive.set(
      outcomeIndex === 2
        ? '#E05A1B'
        : '#7A2D16',
    )
  })

  return (
    <group
      ref={group}
      position={position}
    >
      <mesh position={[-1.05, 0, 0]}>
        <boxGeometry
          args={[0.035, 3, 0.035]}
        />

        <primitive
          object={frameMaterial}
          attach="material"
        />
      </mesh>

      <mesh position={[1.05, 0, 0]}>
        <boxGeometry
          args={[0.035, 3, 0.035]}
        />

        <primitive
          object={frameMaterial}
          attach="material"
        />
      </mesh>

      <mesh position={[0, 1.48, 0]}>
        <boxGeometry
          args={[2.13, 0.035, 0.035]}
        />

        <primitive
          object={frameMaterial}
          attach="material"
        />
      </mesh>

      <mesh position={[0, -1.48, 0]}>
        <boxGeometry
          args={[2.13, 0.035, 0.035]}
        />

        <primitive
          object={frameMaterial}
          attach="material"
        />
      </mesh>

      <GateScanner active={active} />

      <Html
        center
        position={[0, 1.82, 0]}
        style={{
          pointerEvents: 'none',
          whiteSpace: 'nowrap',
        }}
      >
        <div
          className={`font-mono text-[8px] uppercase tracking-[0.2em] transition-colors duration-500 ${
            active
              ? outcomeIndex === 2
                ? 'text-[#FF7A2C]'
                : 'text-[#D8CCC1]'
              : 'text-[#65564D]'
          }`}
        >
          {label}
        </div>
      </Html>
    </group>
  )
}

function ToolRequest({
  activeOutcome,
  confirmed,
}: ClearanceSceneProps) {
  const group = useRef<THREE.Group>(null)
  const shell = useRef<THREE.Mesh>(null)
  const inner = useRef<THREE.Mesh>(null)
  const orbitRing = useRef<THREE.Mesh>(null)

  const targetPosition = useMemo(
    () => new THREE.Vector3(),
    [],
  )

  useFrame((state, delta) => {
    if (!group.current) {
      return
    }

    /*
     * The request now uses exactly the same X positions
     * and almost the same Z depth as the three gates.
     *
     * This prevents perspective from pushing the request
     * outside the left or right frame.
     */
    const targetX =
      activeOutcome === 0
        ? -3
        : activeOutcome === 1
          ? 3
          : 0

    const targetZ = confirmed
      ? -4.05
      : activeOutcome === 2
        ? -3.38
        : -3.32

    targetPosition.set(
      targetX,
      0,
      targetZ,
    )

    const movementSmoothing =
      1 - Math.exp(-delta * 3.4)

    group.current.position.lerp(
      targetPosition,
      movementSmoothing,
    )

    /*
     * Extra protection against the object travelling
     * beyond the outside gate centres.
     */
    group.current.position.x =
      THREE.MathUtils.clamp(
        group.current.position.x,
        -3,
        3,
      )

    group.current.rotation.y +=
      delta * (confirmed ? 2.2 : 0.65)

    group.current.rotation.x =
      Math.sin(
        state.clock.elapsedTime * 1.35,
      ) * 0.07

    const idlePulse =
      0.76 +
      Math.sin(
        state.clock.elapsedTime * 3,
      ) *
        0.035

    const confirmedPulse =
      0.48 +
      Math.sin(
        state.clock.elapsedTime * 7,
      ) *
        0.035

    group.current.scale.setScalar(
      confirmed
        ? confirmedPulse
        : idlePulse,
    )

    if (shell.current) {
      shell.current.rotation.z +=
        delta * 0.65

      shell.current.rotation.x -=
        delta * 0.24
    }

    if (inner.current) {
      inner.current.rotation.x -=
        delta * 1.2

      inner.current.rotation.y +=
        delta * 1.5
    }

    if (orbitRing.current) {
      orbitRing.current.rotation.z +=
        delta * 0.45
    }
  })

  return (
    <group
      ref={group}
      position={[0, 0, -3.32]}
    >
      <mesh ref={shell}>
        <octahedronGeometry
          args={[0.34, 1]}
        />

        <meshStandardMaterial
          color="#3A1A0E"
          emissive="#E05A1B"
          emissiveIntensity={
            confirmed ? 6 : 2.8
          }
          metalness={0.68}
          roughness={0.18}
          transparent
          opacity={0.82}
          wireframe
          toneMapped={false}
        />
      </mesh>

      <mesh ref={inner}>
        <icosahedronGeometry
          args={[0.155, 2]}
        />

        <meshStandardMaterial
          color="#FFF2C4"
          emissive="#FF8A3D"
          emissiveIntensity={8}
          metalness={0.25}
          roughness={0.06}
          toneMapped={false}
        />
      </mesh>

      <mesh
        ref={orbitRing}
        rotation={[Math.PI / 2, 0, 0]}
      >
        <torusGeometry
          args={[
            0.43,
            0.009,
            8,
            80,
          ]}
        />

        <meshBasicMaterial
          color="#F06A24"
          transparent
          opacity={0.62}
          toneMapped={false}
        />
      </mesh>

      <pointLight
        color="#FF7A26"
        intensity={9}
        distance={3}
        decay={2}
      />
    </group>
  )
}


function PolicySeal({
  active,
  confirmed,
}: {
  active: boolean
  confirmed: boolean
}) {
  const group = useRef<THREE.Group>(null)
  const outerRing = useRef<THREE.Mesh>(null)
  const innerRing = useRef<THREE.Mesh>(null)

  useFrame((state, delta) => {
    if (group.current) {
      group.current.rotation.y +=
        delta * (active ? 0.28 : 0.08)

      group.current.position.y =
        Math.sin(
          state.clock.elapsedTime * 0.75,
        ) * 0.06

      const targetScale = confirmed
        ? 1.12
        : active
          ? 1
          : 0.78

      const smoothing =
        1 - Math.exp(-delta * 4)

      group.current.scale.setScalar(
        THREE.MathUtils.lerp(
          group.current.scale.x,
          targetScale,
          smoothing,
        ),
      )
    }

    if (outerRing.current) {
      outerRing.current.rotation.z +=
        delta * (active ? 0.52 : 0.12)
    }

    if (innerRing.current) {
      innerRing.current.rotation.z -=
        delta * (active ? 0.7 : 0.16)
    }
  })

  return (
    <group
      ref={group}
      position={[0, 0, -4.25]}
    >
      <mesh>
        <icosahedronGeometry
          args={[0.78, 2]}
        />

        <meshStandardMaterial
          color="#33160C"
          emissive="#E05A1B"
          emissiveIntensity={
            active ? 3.2 : 0.7
          }
          metalness={0.72}
          roughness={0.18}
          wireframe
        />
      </mesh>

      <mesh>
        <octahedronGeometry
          args={[0.35, 2]}
        />

        <meshStandardMaterial
          color="#FFF0B8"
          emissive="#FF8A3D"
          emissiveIntensity={
            confirmed ? 10 : 5
          }
          metalness={0.32}
          roughness={0.08}
          toneMapped={false}
        />
      </mesh>

      <mesh ref={outerRing}>
        <torusGeometry
          args={[1.18, 0.018, 12, 120]}
        />

        <meshBasicMaterial
          color="#E05A1B"
          transparent
          opacity={active ? 0.72 : 0.18}
          toneMapped={false}
        />
      </mesh>

      <mesh
        ref={innerRing}
        rotation={[0.72, 0.25, 0]}
      >
        <torusGeometry
          args={[1.46, 0.01, 10, 120]}
        />

        <meshBasicMaterial
          color="#E8E2D5"
          transparent
          opacity={active ? 0.26 : 0.06}
          toneMapped={false}
        />
      </mesh>

      <pointLight
        color="#E05A1B"
        intensity={active ? 24 : 5}
        distance={8}
        decay={2}
      />
    </group>
  )
}

function DecisionShockwave({
  active,
}: {
  active: boolean
}) {
  const ring = useRef<THREE.Mesh>(null)
  const material =
    useRef<THREE.MeshBasicMaterial>(null)
  const startedAt = useRef(-1)

  useEffect(() => {
    if (active) {
      startedAt.current = -1
    }
  }, [active])

  useFrame((state) => {
    if (!active) {
      return
    }

    if (startedAt.current < 0) {
      startedAt.current =
        state.clock.elapsedTime
    }

    const elapsed =
      state.clock.elapsedTime -
      startedAt.current

    const progress =
      clamp01(elapsed / 1.3)

    const expansion =
      easeOutCubic(progress)

    if (ring.current) {
      ring.current.scale.setScalar(
        THREE.MathUtils.lerp(
          0.2,
          5.2,
          expansion,
        ),
      )
    }

    if (material.current) {
      material.current.opacity =
        0.68 * (1 - progress)
    }
  })

  if (!active) {
    return null
  }

  return (
    <mesh
      ref={ring}
      position={[0, 0, -3.9]}
    >
      <torusGeometry
        args={[1, 0.018, 12, 160]}
      />

      <meshBasicMaterial
        ref={material}
        color="#FFD27A"
        transparent
        opacity={0.68}
        blending={THREE.AdditiveBlending}
        depthWrite={false}
        toneMapped={false}
      />
    </mesh>
  )
}

function PolicyChamberScene({
  activeOutcome,
  confirmed,
}: ClearanceSceneProps) {
  return (
    <>
      <ClearanceTunnel />

      <GateFrame
        position={[-3, 0, -3.5]}
        label="Deny"
        active={activeOutcome === 0}
        passed={activeOutcome > 0}
        retract={confirmed}
        outcomeIndex={0}
      />

      <GateFrame
        position={[3, 0, -3.5]}
        label="Require approval"
        active={activeOutcome === 1}
        passed={activeOutcome > 1}
        retract={confirmed}
        outcomeIndex={1}
      />

      <GateFrame
        position={[0, 0, -3.5]}
        label="Allow"
        active={activeOutcome === 2}
        passed={false}
        retract={false}
        outcomeIndex={2}
      />

      <ToolRequest
        activeOutcome={activeOutcome}
        confirmed={confirmed}
      />

      <PolicySeal
        active={activeOutcome === 2}
        confirmed={confirmed}
      />

      <DecisionShockwave
        active={confirmed}
      />

      <Sparkles
        count={62}
        size={1.1}
        speed={0.13}
        opacity={0.24}
        scale={[12, 6.5, 16]}
        color="#D94F18"
      />

      <gridHelper
        args={[
          32,
          32,
          '#4B2418',
          '#1D120E',
        ]}
        position={[0, -3.2, -4]}
      />
    </>
  )
}

function ControlNexusScene({
  phase,
  activeOutcome,
  confirmed,
}: {
  phase: ExperiencePhase
  activeOutcome: number
  confirmed: boolean
}) {
  return (
    <>
      <color
        attach="background"
        args={['#060505']}
      />

      <fog
        attach="fog"
        args={['#060505', 8, 30]}
      />

      <CameraRig phase={phase} />

      <ambientLight intensity={0.28} />

      <directionalLight
        position={[4, 8, 6]}
        color="#E8E2D5"
        intensity={2.1}
      />

      <pointLight
        position={[-7, 2, 4]}
        color="#5C2A1E"
        intensity={13}
        distance={15}
      />

      <pointLight
        position={[7, -1, 2]}
        color="#B7410E"
        intensity={10}
        distance={14}
      />

      <Stars
        radius={45}
        depth={24}
        count={1200}
        factor={1.3}
        saturation={0}
        fade
        speed={0.18}
      />

      {(phase === 'network' ||
        phase === 'burst') && (
        <>
          <Sparkles
            count={130}
            size={1.8}
            speed={0.2}
            opacity={0.32}
            scale={[18, 10, 14]}
            color="#B7410E"
          />

          <NetworkScene phase={phase} />
        </>
      )}

      {(phase === 'handoff' ||
        phase === 'clearance') && (
        <PolicyChamberScene
          activeOutcome={activeOutcome}
          confirmed={confirmed}
        />
      )}

      <EffectComposer multisampling={4}>
        <Bloom
          intensity={
            phase === 'burst'
              ? 2.4
              : phase === 'handoff'
                ? 1.85
                : confirmed
                  ? 1.55
                  : 1.15
          }
          luminanceThreshold={
            phase === 'burst'
              ? 0.08
              : phase === 'handoff'
                ? 0.16
                : 0.28
          }
          luminanceSmoothing={0.3}
          mipmapBlur
        />

        <Vignette
          eskil={false}
          offset={0.16}
          darkness={
            phase === 'burst'
              ? 0.42
              : phase === 'handoff'
                ? 0.58
                : 0.92
          }
        />
      </EffectComposer>
    </>
  )
}

function BurstFlash() {
  return (
    <div className="pointer-events-none absolute inset-0 z-30 overflow-hidden">
      <motion.div
        initial={{
          opacity: 0,
          scale: 0.1,
        }}
        animate={{
          opacity: [
            0,
            0.12,
            1,
            0.42,
            0,
          ],
          scale: [
            0.1,
            0.25,
            2.4,
            5.5,
            7,
          ],
        }}
        transition={{
          duration: 1.9,
          times: [
            0,
            0.25,
            0.52,
            0.76,
            1,
          ],
          ease: 'easeOut',
        }}
        className="
          absolute
          left-1/2
          top-1/2
          aspect-square
          w-[46vmin]
          -translate-x-1/2
          -translate-y-1/2
          rounded-full
          bg-[radial-gradient(circle,#FFF6D8_0%,#FFD27A_18%,#FF8A3D_46%,#B7410E_70%,transparent_100%)]
          mix-blend-screen
        "
      />

      <motion.div
        initial={{
          opacity: 0,
        }}
        animate={{
          opacity: [
            0,
            0,
            0.92,
            0.34,
            0,
          ],
        }}
        transition={{
          duration: 1.9,
          times: [
            0,
            0.4,
            0.57,
            0.76,
            1,
          ],
          ease: 'easeOut',
        }}
        className="absolute inset-0 bg-[#FFF0C2] mix-blend-screen"
      />

      <motion.div
        initial={{
          opacity: 0,
          scaleX: 0,
        }}
        animate={{
          opacity: [0, 1, 0],
          scaleX: [0, 1, 1.5],
        }}
        transition={{
          duration: 1.2,
          delay: 0.6,
          ease: 'easeOut',
        }}
        className="
          absolute
          left-0
          right-0
          top-1/2
          h-px
          origin-center
          bg-[#FFF0C2]
          shadow-[0_0_40px_8px_rgba(255,210,122,0.8)]
        "
      />
    </div>
  )
}

function BurstToClearanceBridge() {
  return (
    <motion.div
      initial={{ opacity: 1 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.2 }}
      className="pointer-events-none absolute inset-0 z-40 overflow-hidden"
    >
      {/* The burst afterglow stays on-screen while the policy chamber loads. */}
      <motion.div
        initial={{ opacity: 1 }}
        animate={{
          opacity: [1, 0.96, 0.5, 0],
        }}
        transition={{
          duration: 1.7,
          times: [0, 0.18, 0.58, 1],
          ease: [0.22, 1, 0.36, 1],
        }}
        className="absolute inset-0 bg-[radial-gradient(circle_at_center,#FFF7DD_0%,rgba(255,222,154,0.96)_12%,rgba(255,139,61,0.78)_34%,rgba(183,65,14,0.28)_62%,transparent_86%)] mix-blend-screen"
      />

      {/* The final burst condenses into a portal before opening again. */}
      <motion.div
        initial={{
          opacity: 0.85,
          scale: 5.4,
        }}
        animate={{
          opacity: [0.85, 1, 0.72, 0],
          scale: [5.4, 1.08, 1.28, 3.4],
        }}
        transition={{
          duration: 1.7,
          times: [0, 0.34, 0.6, 1],
          ease: [0.22, 1, 0.36, 1],
        }}
        className="absolute left-1/2 top-1/2 aspect-square w-[36vmin] -translate-x-1/2 -translate-y-1/2 rounded-full border border-[#FFDFA0]/90 shadow-[0_0_28px_6px_rgba(255,166,78,0.42),inset_0_0_26px_rgba(255,238,195,0.28)]"
      />

      <motion.div
        initial={{
          opacity: 0.9,
          scale: 0.22,
        }}
        animate={{
          opacity: [0.9, 1, 0],
          scale: [0.22, 1.08, 4.8],
        }}
        transition={{
          duration: 1.45,
          delay: 0.18,
          times: [0, 0.42, 1],
          ease: 'easeOut',
        }}
        className="absolute left-1/2 top-1/2 aspect-square w-[24vmin] -translate-x-1/2 -translate-y-1/2 rounded-full border border-[#FF8A3D]/80 shadow-[0_0_34px_8px_rgba(255,116,41,0.38)]"
      />

      {/* A clean horizontal energy seam connects both environments. */}
      <motion.div
        initial={{
          opacity: 0,
          scaleX: 0,
        }}
        animate={{
          opacity: [0, 1, 0.5, 0],
          scaleX: [0, 1, 1.2, 1.35],
        }}
        transition={{
          duration: 1.35,
          delay: 0.12,
          times: [0, 0.28, 0.72, 1],
          ease: 'easeOut',
        }}
        className="absolute left-[8%] right-[8%] top-1/2 h-px origin-center bg-gradient-to-r from-transparent via-[#FFF0C2] to-transparent shadow-[0_0_28px_5px_rgba(255,205,125,0.72)]"
      />

      {/* Small fragments continue through the portal instead of stopping suddenly. */}
      {Array.from({ length: 10 }).map((_, index) => {
        const angle = (index / 10) * Math.PI * 2
        const x = Math.cos(angle) * 34
        const y = Math.sin(angle) * 34

        return (
          <motion.span
            key={index}
            initial={{
              left: '50%',
              top: '50%',
              opacity: 0.9,
              scale: 1,
            }}
            animate={{
              left: `${50 + x}%`,
              top: `${50 + y}%`,
              opacity: 0,
              scale: 0.25,
              rotate: 180 + index * 24,
            }}
            transition={{
              duration: 1.35,
              delay: index * 0.025,
              ease: [0.22, 1, 0.36, 1],
            }}
            className="absolute h-1.5 w-1.5 -translate-x-1/2 -translate-y-1/2 bg-[#FFD27A] shadow-[0_0_12px_rgba(255,138,61,0.9)]"
          />
        )
      })}
    </motion.div>
  )
}

const POLICY_HEADING_SHADOW = `
  0 3px 18px rgba(0, 0, 0, 0.72),
  0 1px 4px rgba(0, 0, 0, 0.88),
  0 0 22px rgba(255, 112, 46, 0.08)
`

const POLICY_BODY_SHADOW = `
  0 2px 8px rgba(0, 0, 0, 0.86),
  0 1px 2px rgba(0, 0, 0, 0.92)
`

const POLICY_LABEL_SHADOW = `
  0 1px 6px rgba(0, 0, 0, 0.92),
  0 0 10px rgba(0, 0, 0, 0.42)
`

function ClearanceOverlay({
  activeOutcome,
  confirmed,
}: ClearanceOverlayProps) {
  return (
    <motion.div
      initial={{
        opacity: 0,
        filter: 'blur(7px)',
      }}
      animate={{
        opacity: 1,
        filter: 'blur(0px)',
      }}
      exit={{
        opacity: 0,
        filter: 'blur(4px)',
      }}
      transition={{
        duration: 1.25,
        delay: 0.18,
        ease: [0.22, 1, 0.36, 1],
      }}
      className="pointer-events-none absolute inset-0 z-20 overflow-hidden"
    >
      {/* Warm atmosphere that preserves the 3D scene */}
      <motion.div
        aria-hidden="true"
        animate={{
          opacity: confirmed
            ? [0.2, 0.42, 0.2]
            : [0.12, 0.25, 0.12],
          scale: [0.96, 1.06, 0.96],
        }}
        transition={{
          duration: confirmed ? 3.2 : 5,
          repeat: Infinity,
          ease: 'easeInOut',
        }}
        className="absolute -bottom-[24%] -left-[24%] h-[88%] w-[88%] rounded-full bg-[radial-gradient(ellipse_at_center,rgba(255,111,43,0.12)_0%,rgba(217,79,24,0.05)_42%,transparent_74%)] blur-2xl"
      />

      {/* Soft selected-gate light */}
      <motion.div
        aria-hidden="true"
        animate={{
          opacity: confirmed
            ? [0.12, 0.28, 0.12]
            : 0.08,
          scale: confirmed
            ? [0.9, 1.12, 0.9]
            : 1,
        }}
        transition={{
          duration: 2.8,
          repeat: confirmed ? Infinity : 0,
          ease: 'easeInOut',
        }}
        className="absolute left-1/2 top-[42%] h-[42rem] w-[42rem] -translate-x-1/2 -translate-y-1/2 rounded-full bg-[radial-gradient(circle,rgba(255,117,45,0.12)_0%,rgba(217,79,24,0.035)_42%,transparent_72%)] blur-3xl"
      />

      {/* Fine upper guide line */}
      <motion.div
        aria-hidden="true"
        initial={{ scaleX: 0, opacity: 0 }}
        animate={{ scaleX: 1, opacity: 0.34 }}
        transition={{
          delay: 0.25,
          duration: 1.2,
          ease: [0.22, 1, 0.36, 1],
        }}
        className="absolute left-0 top-[6.75rem] h-px w-[34%] origin-left bg-gradient-to-r from-transparent via-[#C94B18] to-transparent"
      />

      <header className="absolute left-0 right-0 top-0 flex items-start justify-between px-5 py-5 sm:px-8 sm:py-7 lg:px-10">
        <div>
          <p
            style={{ textShadow: POLICY_BODY_SHADOW }}
            className="font-display text-sm font-bold uppercase tracking-[0.3em] text-[#FFF9F1] sm:text-base"
          >
            AgentGrid
          </p>

          <p
            style={{ textShadow: POLICY_LABEL_SHADOW }}
            className="mt-2 font-mono text-[8px] font-medium uppercase tracking-[0.25em] text-[#C9BEB4] sm:text-[9px]"
          >
            Policy clearance chamber
          </p>
        </div>

        <motion.div
          animate={{
            borderColor: confirmed
              ? 'rgba(242, 102, 36, 0.85)'
              : 'rgba(119, 49, 24, 0.72)',
            backgroundColor: confirmed
              ? 'rgba(217, 79, 24, 0.08)'
              : 'rgba(22, 11, 7, 0.18)',
          }}
          transition={{ duration: 0.5 }}
          className="flex items-center gap-3 border px-3 py-2 backdrop-blur-[2px]"
        >
          <span className="relative flex h-1.5 w-1.5">
            {!confirmed && (
              <span className="absolute inline-flex h-full w-full animate-ping bg-[#F46A28] opacity-50" />
            )}

            <motion.span
              animate={{
                scale: confirmed
                  ? [1, 1.5, 1]
                  : 1,
                backgroundColor: confirmed
                  ? '#FF712E'
                  : '#F6F1EA',
                boxShadow: confirmed
                  ? '0 0 14px rgba(255,113,46,0.9)'
                  : '0 0 8px rgba(246,241,234,0.35)',
              }}
              transition={{
                duration: 1.6,
                repeat: confirmed ? Infinity : 0,
              }}
              className="relative inline-flex h-1.5 w-1.5"
            />
          </span>

          <span
            style={{ textShadow: POLICY_LABEL_SHADOW }}
            className={`font-mono text-[8px] font-semibold uppercase tracking-[0.18em] sm:text-[9px] ${
              confirmed
                ? 'text-[#FF8A4A]'
                : 'text-[#E2D8CF]'
            }`}
          >
            {confirmed
              ? 'Clearance granted'
              : 'Evaluating policy'}
          </span>
        </motion.div>
      </header>

      <motion.section
        initial={{
          opacity: 0,
          y: 18,
          filter: 'blur(6px)',
        }}
        animate={{
          opacity: 1,
          y: 0,
          filter: 'blur(0px)',
        }}
        transition={{
          delay: 0.15,
          duration: 0.62,
          ease: [0.22, 1, 0.36, 1],
        }}
        className="absolute bottom-[5.8rem] left-0 w-full max-w-[33rem] px-5 sm:bottom-[6.5rem] sm:px-8 lg:max-w-[37rem] lg:px-10"
      >
        <motion.div
          initial={{ scaleY: 0 }}
          animate={{ scaleY: 1 }}
          transition={{
            delay: 0.25,
            duration: 0.8,
            ease: [0.22, 1, 0.36, 1],
          }}
          className="absolute bottom-0 left-5 top-0 w-px origin-bottom bg-gradient-to-b from-transparent via-[#D94F18] to-transparent opacity-55 sm:left-8 lg:left-10"
        />

        <div className="pl-5 sm:pl-6">
          <motion.p
            initial={{ opacity: 0, x: -8 }}
            animate={{ opacity: 1, x: 0 }}
            transition={{
              delay: 0.26,
              duration: 0.45,
            }}
            style={{ textShadow: POLICY_LABEL_SHADOW }}
            className="font-mono text-[8px] font-semibold uppercase tracking-[0.24em] text-[#FF712E] sm:text-[9px]"
          >
            Deterministic policy decision
          </motion.p>

          <motion.h1
            initial={{
              opacity: 0,
              y: 14,
              backgroundPosition: '180% 50%',
            }}
            animate={{
              opacity: 1,
              y: 0,
              backgroundPosition: '-40% 50%',
            }}
            transition={{
              opacity: {
                delay: 0.32,
                duration: 0.55,
              },
              y: {
                delay: 0.32,
                duration: 0.55,
              },
              backgroundPosition: {
                delay: 0.35,
                duration: 2.2,
                ease: 'easeOut',
              },
            }}
            style={{
              textShadow: POLICY_HEADING_SHADOW,
              backgroundSize: '220% 100%',
              WebkitBackgroundClip: 'text',
              WebkitTextFillColor: 'transparent',
              backgroundClip: 'text',
            }}
            className="mt-3 bg-gradient-to-r from-[#FFFDF8] via-[#FFF8EE] to-[#CFC2B7] font-display text-[2.4rem] font-bold uppercase leading-[0.86] tracking-[-0.065em] sm:text-[3.1rem] lg:text-[3.8rem]"
          >
            Policy
          </motion.h1>

          <motion.p
            initial={{ opacity: 0, x: -10 }}
            animate={{ opacity: 1, x: 0 }}
            transition={{
              delay: 0.48,
              duration: 0.52,
            }}
            style={{ textShadow: POLICY_HEADING_SHADOW }}
            className="font-display text-[2.4rem] font-bold uppercase leading-[0.86] tracking-[-0.065em] text-[#FF6424] sm:text-[3.1rem] lg:text-[3.8rem]"
          >
            Clearance
          </motion.p>

          <motion.p
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{
              delay: 0.52,
              duration: 0.5,
            }}
            style={{ textShadow: POLICY_BODY_SHADOW }}
            className="mt-5 max-w-[30rem] font-display text-[12px] font-medium leading-[1.65] tracking-[-0.01em] text-[#E8E0D8] sm:text-[14px] sm:leading-[1.7]"
          >
            Identity, tool risk and supplied arguments
            verified against the active workspace policy.
          </motion.p>

          <motion.div
            initial={{ opacity: 0, x: -10 }}
            animate={{ opacity: 1, x: 0 }}
            transition={{
              delay: 0.62,
              duration: 0.5,
            }}
            className="mt-4 flex max-w-[32rem] items-center gap-3"
          >
            <span className="h-px w-8 shrink-0 bg-[#F25E20] shadow-[0_0_8px_rgba(242,94,32,0.55)]" />

            <span className="h-1 w-1 shrink-0 bg-[#FF712E] shadow-[0_0_8px_rgba(255,113,46,0.72)]" />

            <p
              style={{ textShadow: POLICY_LABEL_SHADOW }}
              className="break-all font-mono text-[7px] font-semibold uppercase tracking-[0.16em] text-[#D8CDC4] sm:text-[8px]"
            >
              get_forecast
              {' // '}
              Warsaw
              {' // '}
              {POLICY_DETAILS[activeOutcome]}
            </p>
          </motion.div>
        </div>
      </motion.section>

      <motion.div
        initial={{ opacity: 0, y: 16 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{
          delay: 0.4,
          duration: 0.55,
          ease: [0.22, 1, 0.36, 1],
        }}
        className="absolute bottom-5 left-5 right-5 sm:bottom-7 sm:left-8 sm:right-8 lg:left-10 lg:right-10"
      >
        <div className="relative grid grid-cols-3 border border-[#73331D]/70 bg-[#160B07]/20 backdrop-blur-[2px]">
          <motion.div
            aria-hidden="true"
            animate={{
              left: `${activeOutcome * 33.333333}%`,
            }}
            transition={{
              duration: 0.55,
              ease: [0.22, 1, 0.36, 1],
            }}
            className="absolute bottom-0 h-px w-1/3 bg-[#F26724] shadow-[0_0_12px_rgba(242,103,36,0.7)]"
          />

          {POLICY_OUTCOMES.map(
            (outcome, index) => {
              const isActive =
                activeOutcome === index

              const isPast =
                activeOutcome > index

              return (
                <motion.div
                  key={outcome}
                  animate={{
                    backgroundColor:
                      isActive
                        ? index === 2
                          ? 'rgba(217,79,24,0.1)'
                          : 'rgba(255,248,238,0.025)'
                        : 'rgba(0,0,0,0)',
                  }}
                  transition={{ duration: 0.4 }}
                  className="relative flex min-h-11 items-center justify-center border-r border-[#73331D]/55 px-2 last:border-r-0 sm:min-h-12"
                >
                  <motion.span
                    animate={{
                      opacity: isActive
                        ? 1
                        : isPast
                          ? 0.34
                          : 0.58,
                      scale: isActive
                        ? 1.04
                        : 1,
                    }}
                    transition={{ duration: 0.35 }}
                    style={{ textShadow: POLICY_LABEL_SHADOW }}
                    className={`flex items-center gap-2 text-center font-mono text-[7px] font-semibold uppercase tracking-[0.13em] sm:text-[8px] ${
                      isActive
                        ? index === 2
                          ? 'text-[#FF7C3A]'
                          : 'text-[#FFF5EB]'
                        : 'text-[#C2B4AA]'
                    }`}
                  >
                    {outcome}

                    {index === 2 && confirmed && (
                      <motion.span
                        initial={{
                          opacity: 0,
                          scale: 0,
                        }}
                        animate={{
                          opacity: 1,
                          scale: 1,
                        }}
                        transition={{
                          type: 'spring',
                          stiffness: 240,
                          damping: 16,
                        }}
                      >
                        <Check
                          size={11}
                          strokeWidth={2.3}
                          className="text-[#FF7C3A]"
                        />
                      </motion.span>
                    )}
                  </motion.span>
                </motion.div>
              )
            },
          )}
        </div>
      </motion.div>
    </motion.div>
  )
}

function LogoMergeTransition({
  onComplete,
}: {
  onComplete: () => void
}) {
  useEffect(() => {
    const timer = window.setTimeout(() => {
      onComplete()
    }, 4300)

    return () => {
      window.clearTimeout(timer)
    }
  }, [onComplete])

  return (
    <motion.div
      initial={{ opacity: 1 }}
      animate={{
        opacity: [1, 1, 1, 0],
      }}
      transition={{
        duration: 4.3,
        times: [0, 0.68, 0.84, 1],
        ease: [0.22, 1, 0.36, 1],
      }}
      className="pointer-events-none absolute inset-0 z-[100] flex items-center justify-center overflow-hidden bg-[#060505]"
    >
      <motion.div
        initial={{ opacity: 0 }}
        animate={{ opacity: [0, 0.2, 0.12, 0] }}
        transition={{
          duration: 4.1,
          times: [0, 0.36, 0.72, 1],
        }}
        className="absolute inset-0 bg-[radial-gradient(circle_at_center,rgba(224,90,27,0.34),rgba(183,65,14,0.08)_28%,transparent_58%)]"
      />

      <div className="absolute inset-0 bg-[linear-gradient(rgba(255,255,255,0.016)_1px,transparent_1px),linear-gradient(90deg,rgba(255,255,255,0.016)_1px,transparent_1px)] bg-[size:56px_56px] [mask-image:radial-gradient(circle_at_center,black,transparent_74%)]" />

      <motion.div
        initial={{ opacity: 0, scaleY: 0 }}
        animate={{
          opacity: [0, 0, 0.55, 0.18, 0],
          scaleY: [0, 0, 1, 1, 0.5],
        }}
        transition={{
          duration: 3.7,
          times: [0, 0.28, 0.48, 0.78, 1],
          ease: 'easeOut',
        }}
        className="absolute left-1/2 top-0 h-full w-px -translate-x-1/2 origin-center bg-gradient-to-b from-transparent via-[#E05A1B] to-transparent"
      />

      <motion.div
        initial={{ opacity: 0, scaleX: 0 }}
        animate={{
          opacity: [0, 0, 0.85, 0.25, 0],
          scaleX: [0, 0, 1, 1.35, 1.7],
        }}
        transition={{
          duration: 2.15,
          delay: 1.45,
          times: [0, 0.12, 0.42, 0.72, 1],
          ease: 'easeOut',
        }}
        className="absolute left-1/2 top-1/2 h-px w-[70vw] max-w-5xl -translate-x-1/2 bg-[#FFD27A] shadow-[0_0_34px_7px_rgba(224,90,27,0.42)]"
      />

      <div className="relative z-10 flex flex-col items-center px-5 text-center">
        <div className="flex items-center justify-center gap-[0.055em] overflow-visible font-display text-[clamp(3.25rem,10vw,9rem)] font-semibold uppercase leading-[0.8] tracking-[-0.09em]">
          <motion.span
            initial={{
              x: '-58vw',
              opacity: 0,
              filter: 'blur(20px)',
            }}
            animate={{
              x: ['-58vw', '-58vw', 0, 0],
              opacity: [0, 1, 1, 1],
              filter: [
                'blur(20px)',
                'blur(8px)',
                'blur(0px)',
                'blur(0px)',
              ],
            }}
            transition={{
              duration: 2.15,
              times: [0, 0.12, 0.78, 1],
              ease: [0.22, 1, 0.36, 1],
            }}
            className="block text-[#E8E2D5]"
          >
            Agent
          </motion.span>

          <motion.span
            initial={{
              x: '58vw',
              opacity: 0,
              filter: 'blur(20px)',
            }}
            animate={{
              x: ['58vw', '58vw', 0, 0],
              opacity: [0, 1, 1, 1],
              filter: [
                'blur(20px)',
                'blur(8px)',
                'blur(0px)',
                'blur(0px)',
              ],
            }}
            transition={{
              duration: 2.15,
              times: [0, 0.12, 0.78, 1],
              ease: [0.22, 1, 0.36, 1],
            }}
            className="block text-[#E05A1B]"
          >
            Grid
          </motion.span>
        </div>

        <motion.div
          initial={{ opacity: 0, scale: 0.35, rotate: 45 }}
          animate={{
            opacity: [0, 0, 1, 1, 0],
            scale: [0.35, 0.35, 1, 1.7, 3.2],
            rotate: [45, 45, 45, 135, 225],
          }}
          transition={{
            duration: 2.1,
            delay: 1.3,
            times: [0, 0.16, 0.42, 0.72, 1],
            ease: 'easeOut',
          }}
          className="absolute left-1/2 top-[43%] h-3 w-3 -translate-x-1/2 -translate-y-1/2 border border-[#FFF0B8] bg-[#E05A1B] shadow-[0_0_38px_14px_rgba(224,90,27,0.52)]"
        />

        <motion.p
          initial={{ opacity: 0, y: 12 }}
          animate={{
            opacity: [0, 0, 1, 1, 0],
            y: [12, 12, 0, 0, -8],
          }}
          transition={{
            duration: 3.55,
            delay: 0.28,
            times: [0, 0.36, 0.52, 0.82, 1],
          }}
          className="mt-8 font-mono text-[8px] uppercase tracking-[0.3em] text-[#8D8178] sm:text-[10px]"
        >
          Govern every agent action
        </motion.p>

        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: [0, 0, 1, 1, 0] }}
          transition={{
            duration: 3.35,
            delay: 0.55,
            times: [0, 0.5, 0.66, 0.86, 1],
          }}
          className="mt-4 flex items-center gap-2 font-mono text-[7px] uppercase tracking-[0.2em] text-[#C84A15] sm:text-[8px]"
        >
          <span className="h-1 w-1 animate-pulse bg-[#E05A1B]" />
          Opening control plane
        </motion.div>
      </div>

      <motion.div
        initial={{ scale: 0.1, opacity: 0 }}
        animate={{
          scale: [0.1, 0.1, 1, 18],
          opacity: [0, 0, 0.42, 0],
        }}
        transition={{
          duration: 1.45,
          delay: 2.48,
          times: [0, 0.14, 0.38, 1],
          ease: 'easeOut',
        }}
        className="absolute left-1/2 top-1/2 aspect-square w-16 -translate-x-1/2 -translate-y-1/2 rounded-full border border-[#E05A1B]"
      />
    </motion.div>
  )
}

type DashboardExecution =
  DashboardSnapshot['executions'][number]

function formatExecutionStatus(status: string) {
  if (status === 'awaiting_approval') {
    return 'Approval'
  }

  return status
    .split('_')
    .map((word) =>
      word.length === 0
        ? word
        : `${word[0].toUpperCase()}${word.slice(1)}`,
    )
    .join(' ')
}

function formatExecutionDuration(
  execution: DashboardExecution,
) {
  if (execution.duration_ms !== null) {
    return `${execution.duration_ms} ms`
  }

  if (execution.status === 'awaiting_approval') {
    return 'Waiting'
  }

  if (execution.status === 'running') {
    return 'Running'
  }

  return '—'
}

function formatExecutionTime(value: string) {
  const timestamp = Date.parse(value)

  if (Number.isNaN(timestamp)) {
    return 'Unknown'
  }

  const differenceSeconds = Math.round(
    (timestamp - Date.now()) / 1000,
  )

  const absoluteSeconds = Math.abs(
    differenceSeconds,
  )

  if (absoluteSeconds < 60) {
    return 'Just now'
  }

  const relativeTime = new Intl.RelativeTimeFormat(
    'en',
    {
      numeric: 'auto',
    },
  )

  if (absoluteSeconds < 3600) {
    return relativeTime.format(
      Math.round(differenceSeconds / 60),
      'minute',
    )
  }

  if (absoluteSeconds < 86400) {
    return relativeTime.format(
      Math.round(differenceSeconds / 3600),
      'hour',
    )
  }

  return relativeTime.format(
    Math.round(differenceSeconds / 86400),
    'day',
  )
}

function executionStatusClass(status: string) {
  if (status === 'succeeded') {
    return 'text-[#C96B42]'
  }

  if (status === 'awaiting_approval') {
    return 'text-[#B9A88D]'
  }

  if (
    status === 'running' ||
    status === 'pending'
  ) {
    return 'text-[#C58B62]'
  }

  return 'text-[#8C4B42]'
}

function AgentGridLogo({ compact = false }: { compact?: boolean }) {
  return (
    <div className="flex items-center gap-2.5">
      <span className="relative flex h-7 w-7 items-center justify-center border border-[#6F321E] bg-[#120B08]">
        <span className="h-2.5 w-2.5 rotate-45 border border-[#FFD27A]/50 bg-[#E05A1B] shadow-[0_0_14px_3px_rgba(224,90,27,0.35)]" />
      </span>

      <span
        className={`font-display font-semibold uppercase tracking-[-0.055em] ${
          compact ? 'text-base' : 'text-lg'
        }`}
      >
        <span className="text-[#E8E2D5]">Agent</span>
        <span className="text-[#E05A1B]">Grid</span>
      </span>
    </div>
  )
}

type DashboardSection =
  | "overview"
  | "operations"
  | "agents"
  | "executions"
  | "policies"
  | "mcpServers"
  | "auditLog"

type DashboardSectionRow = {
  id: string
  title: string
  detail: string
  meta: string
}

const dashboardNavigationItems = [
  {
    id: "overview",
    label: "Overview",
    icon: LayoutDashboard,
  },
  {
    id: "operations",
    label: "Operations",
    icon: Activity,
  },
  {
    id: "agents",
    label: "Agents",
    icon: Bot,
  },
  {
    id: "executions",
    label: "Executions",
    icon: Workflow,
  },
  {
    id: "policies",
    label: "Policies",
    icon: ShieldCheck,
  },
  {
    id: "mcpServers",
    label: "MCP servers",
    icon: ServerCog,
  },
  {
    id: "auditLog",
    label: "Audit log",
    icon: Database,
  },
] as const

const dashboardSectionCopy: Record<
  DashboardSection,
  {
    eyebrow: string
    title: string
    subtitle: string
  }
> = {
  overview: {
    eyebrow: "Control plane",
    title: "Overview",
    subtitle:
      "Live infrastructure, policy, and execution health.",
  },
  operations: {
    eyebrow: "Runtime observability",
    title: "Operations",
    subtitle:
      "Inspect persistent MCP session health and lifecycle activity.",
  },
  agents: {
    eyebrow: "Agent registry",
    title: "Agents",
    subtitle:
      "Review autonomous clients connected to AgentGrid.",
  },
  executions: {
    eyebrow: "Governed activity",
    title: "Executions",
    subtitle:
      "Inspect recent tool requests and their outcomes.",
  },
  policies: {
    eyebrow: "Decision layer",
    title: "Policies",
    subtitle:
      "Review the rules governing tool execution.",
  },
  mcpServers: {
    eyebrow: "Infrastructure",
    title: "MCP servers",
    subtitle:
      "Inspect registered Model Context Protocol servers.",
  },
  auditLog: {
    eyebrow: "Observability",
    title: "Audit log",
    subtitle:
      "Review immutable control-plane activity.",
  },
}

function DashboardScreen() {
  const isPortfolioDemo =
    import.meta.env.VITE_AGENTGRID_DEMO_MODE === "true"

  const [activeSection, setActiveSection] =
    useState<DashboardSection>("overview")

  const [dashboardSnapshot, setDashboardSnapshot] =
    useState<DashboardSnapshot | null>(null);

  const [dashboardError, setDashboardError] = useState<string | null>(null);

  const [dashboardRefreshing, setDashboardRefreshing] =
    useState(false);

  const [dashboardUpdatedAt, setDashboardUpdatedAt] = useState<Date | null>(
    null,
  );

  const refreshDashboard = useCallback(
    async (signal?: AbortSignal) => {
      setDashboardRefreshing(true)

      try {
        const snapshot =
          await loadDashboardSnapshot(signal)

        if (signal?.aborted) {
          return
        }

        setDashboardSnapshot(snapshot)
        setDashboardError(null)
        setDashboardUpdatedAt(new Date())
      } catch (error: unknown) {
        if (signal?.aborted) {
          return
        }

        setDashboardError(
          error instanceof Error
            ? error.message
            : "Unable to load AgentGrid dashboard data",
        )
      } finally {
        if (!signal?.aborted) {
          setDashboardRefreshing(false)
        }
      }
    },
    [],
  )

  useEffect(() => {
    const controller = new AbortController()

    void refreshDashboard(controller.signal)

    return () => {
      controller.abort()
    }
  }, [refreshDashboard])

  const enabledServers =
    dashboardSnapshot?.servers.filter((server) => server.enabled).length ?? 0;

  const enabledTools =
    dashboardSnapshot?.tools.filter((tool) => tool.enabled).length ?? 0;

  const activePolicies =
    dashboardSnapshot?.policies.filter((policy) => policy.enabled).length ?? 0;

  const succeededExecutions =
    dashboardSnapshot?.executions.filter(
      (execution) =>
        execution.status === 'succeeded',
    ).length ?? 0

  const recentExecutions = useMemo(() => {
    const toolsById = new Map(
      (dashboardSnapshot?.tools ?? []).map(
        (tool) => [tool.id, tool.name] as const,
      ),
    )

    return (
      dashboardSnapshot?.executions ?? []
    )
      .slice(0, 5)
      .map((execution) => ({
        id: execution.id,
        tool:
          toolsById.get(execution.tool_id) ??
          `Tool #${execution.tool_id}`,
        agent: execution.requested_by,
        status: formatExecutionStatus(
          execution.status,
        ),
        statusClass: executionStatusClass(
          execution.status,
        ),
        duration:
          formatExecutionDuration(execution),
        time: formatExecutionTime(
          execution.requested_at,
        ),
      }))
  }, [dashboardSnapshot])

  const isOperational =
    dashboardSnapshot?.status.status === "operational" &&
    dashboardSnapshot.status.accepting_requests &&
    dashboardSnapshot.status.database === "connected";

  const dashboardStats = useMemo(
    () => [
      {
        label: "MCP servers",
        value: dashboardSnapshot
          ? String(dashboardSnapshot.servers.length)
          : "—",
        detail: dashboardError
          ? "Connection unavailable"
          : dashboardSnapshot
            ? `${enabledServers} enabled`
            : "Loading live data",
        icon: ServerCog,
      },
      {
        label: "Discovered tools",
        value: dashboardSnapshot ? String(dashboardSnapshot.tools.length) : "—",
        detail: dashboardError
          ? "Connection unavailable"
          : dashboardSnapshot
            ? `${enabledTools} enabled`
            : "Loading live data",
        icon: Bot,
      },
      {
        label: "Active policies",
        value: dashboardSnapshot ? String(activePolicies) : "—",
        detail: dashboardError
          ? "Connection unavailable"
          : dashboardSnapshot
            ? `${dashboardSnapshot.policies.length} configured`
            : "Loading live data",
        icon: ShieldCheck,
      },
      {
        label: "Recent executions",
        value: dashboardSnapshot
          ? String(
              dashboardSnapshot.executions.length,
            )
          : "—",
        detail: dashboardError
          ? "Connection unavailable"
          : dashboardSnapshot
            ? dashboardSnapshot.executions
                .length === 0
              ? "No execution records yet"
              : `${succeededExecutions} succeeded`
            : "Loading live data",
        icon: Activity,
      },
    ],
    [
      activePolicies,
      dashboardError,
      dashboardSnapshot,
      enabledServers,
      enabledTools,
      succeededExecutions,
    ],
  );

  const networkHealthRows: Array<[string, string, number]> = useMemo(() => {
    const serverTotal = dashboardSnapshot?.servers.length ?? 0;

    const toolTotal = dashboardSnapshot?.tools.length ?? 0;

    const serverPercent =
      serverTotal === 0 ? 0 : Math.round((enabledServers / serverTotal) * 100);

    const toolPercent =
      toolTotal === 0 ? 0 : Math.round((enabledTools / toolTotal) * 100);

    return [
      ["MCP servers", `${enabledServers} / ${serverTotal}`, serverPercent],
      ["Discovered tools", `${enabledTools} / ${toolTotal}`, toolPercent],
      [
        "Policy engine",
        isOperational ? "Healthy" : "Unavailable",
        isOperational ? 100 : 0,
      ],
      [
        "Database",
        dashboardSnapshot ? dashboardSnapshot.status.database : "Unknown",
        dashboardSnapshot?.status.database === "connected" ? 100 : 0,
      ],
    ];
  }, [dashboardSnapshot, enabledServers, enabledTools, isOperational]);

  const systemStatusTitle = dashboardError
    ? "Control plane unavailable"
    : dashboardSnapshot
      ? isOperational
        ? "Control plane healthy"
        : "Control plane degraded"
      : "Checking control plane";

  const systemStatusDetail = dashboardError
    ? "Backend connection unavailable"
    : dashboardSnapshot
      ? `${enabledServers} servers · ${enabledTools} tools`
      : "Loading live status";

  const updatedLabel = dashboardError
    ? "Live data unavailable"
    : dashboardUpdatedAt
      ? `Updated ${dashboardUpdatedAt.toLocaleTimeString([], {
          hour: "2-digit",
          minute: "2-digit",
        })}`
      : "Loading live data";

  const activeSectionCopy =
    dashboardSectionCopy[activeSection]

  const sectionRows =
    useMemo<DashboardSectionRow[]>(() => {
      if (activeSection === "executions") {
        const toolsById = new Map(
          (dashboardSnapshot?.tools ?? []).map(
            (tool) =>
              [tool.id, tool.name] as const,
          ),
        )

        return (
          dashboardSnapshot?.executions.map(
            (execution) => ({
              id: String(execution.id),
              title:
                toolsById.get(
                  execution.tool_id,
                ) ??
                `Tool #${execution.tool_id}`,
              detail:
                `${formatExecutionStatus(
                  execution.status,
                )} · ${execution.requested_by}`,
              meta: formatExecutionTime(
                execution.requested_at,
              ),
            }),
          ) ?? []
        )
      }

      if (activeSection === "policies") {
        return (
          dashboardSnapshot?.policies.map(
            (policy) => ({
              id: String(policy.id),
              title: policy.name,
              detail:
                `${policy.scope_kind} scope · ${
                  policy.enabled
                    ? "Enabled"
                    : "Disabled"
                }`,
              meta: policy.effect
                .replace(/_/g, " ")
                .toUpperCase(),
            }),
          ) ?? []
        )
      }

      if (activeSection === "mcpServers") {
        return (
          dashboardSnapshot?.servers.map(
            (server) => ({
              id: String(server.id),
              title: server.name,
              detail:
                `${server.transport} transport`,
              meta: server.enabled
                ? "ENABLED"
                : "DISABLED",
            }),
          ) ?? []
        )
      }

      return []
    }, [activeSection, dashboardSnapshot])

  const sectionEmptyMessage =
    activeSection === "agents"
      ? "The agent registry API has not been added yet."
      : activeSection === "auditLog"
        ? "The audit-log API has not been added yet."
        : dashboardError
          ? "Live data is currently unavailable."
          : "No records are available for this section."


  return (
    <motion.div
      initial={{
        opacity: 0,
        filter: "blur(18px)",
        scale: 1.025,
      }}
      animate={{
        opacity: 1,
        filter: "blur(0px)",
        scale: 1,
      }}
      transition={{
        duration: 1.15,
        ease: [0.22, 1, 0.36, 1],
      }}
      className="absolute inset-0 z-30 overflow-hidden bg-[#080706] text-[#E8E2D5]"
    >
      <div className="absolute inset-0 bg-[radial-gradient(circle_at_65%_0%,rgba(183,65,14,0.09),transparent_32%)]" />

      <div className="relative flex h-full">
        {isPortfolioDemo && (
          <div className="pointer-events-none absolute right-4 top-4 z-50 max-w-[280px] border border-[#6B2E1A] bg-[#130B07]/95 px-3 py-2 font-mono text-[7px] uppercase leading-4 tracking-[0.12em] text-[#D88A61] shadow-2xl">
            Portfolio demo · sample data · browser-session changes reset on refresh
          </div>
        )}

        <aside className="hidden w-[228px] shrink-0 border-r border-[#2A1A14] bg-[#090706]/95 p-5 lg:flex lg:flex-col">
          <AgentGridLogo />

          <div className="mt-10 space-y-1">
            {dashboardNavigationItems.map((item, index) => {
              const Icon = item.icon;

                const isActive =
                  activeSection === item.id

              return (
                <motion.button
                  key={item.label}
                  initial={{ opacity: 0, x: -12 }}
                  animate={{ opacity: 1, x: 0 }}
                  transition={{
                    delay: 0.35 + index * 0.06,
                    duration: 0.45,
                  }}
                  type="button"
                    onClick={() =>
                      setActiveSection(item.id)
                    }
                    aria-pressed={isActive}
                  className={`flex w-full items-center gap-3 px-3 py-2.5 text-left font-mono text-[9px] uppercase tracking-[0.14em] transition-colors ${
                    isActive
                      ? "border border-[#5F2A18] bg-[#27130B] text-[#F07635]"
                      : "border border-transparent text-[#786E67] hover:bg-[#110C09] hover:text-[#C5B9AF]"
                  }`}
                >
                  <Icon size={14} strokeWidth={1.7} />
                  {item.label}
                </motion.button>
              );
            })}
          </div>

          <div className="mt-auto border border-[#2C1C15] bg-[#0D0907] p-3.5">
            <div className="flex items-center justify-between">
              <span className="font-mono text-[8px] uppercase tracking-[0.16em] text-[#81756D]">
                System status
              </span>
              <span className="h-1.5 w-1.5 bg-[#E05A1B] shadow-[0_0_10px_rgba(224,90,27,0.65)]" />
            </div>
            <p className="mt-3 font-display text-sm text-[#D8CCC2]">
              {systemStatusTitle}
            </p>
            <p className="mt-1 font-mono text-[8px] uppercase tracking-[0.13em] text-[#5F554F]">
              {systemStatusDetail}
            </p>
          </div>
        </aside>

        <div className="flex min-w-0 flex-1 flex-col">
          <header className="flex h-[72px] shrink-0 items-center justify-between border-b border-[#2A1A14] bg-[#090706]/80 px-5 backdrop-blur-xl sm:px-7 lg:px-9">
            <div className="lg:hidden">
              <AgentGridLogo compact />
            </div>

            <div className="hidden lg:block">
              <p className="font-mono text-[8px] uppercase tracking-[0.2em] text-[#746A63]">
                Control plane / {activeSectionCopy.title}
              </p>
              <h1 className="mt-1 font-display text-lg font-medium tracking-[-0.035em] text-[#E8E2D5]">
                Good evening, Eman
              </h1>
            </div>

            <div className="flex items-center gap-3">
              <button
                type="button"
                aria-label="Search"
                className="flex h-9 w-9 items-center justify-center border border-[#302018] bg-[#0B0806] text-[#756A63] transition-colors hover:text-[#E8E2D5]"
              >
                <Search size={15} />
              </button>

              <button
                type="button"
                className="flex h-9 items-center gap-2 border border-[#6B2E1A] bg-[#241108] px-3.5 font-mono text-[8px] uppercase tracking-[0.15em] text-[#F07434] transition-colors hover:bg-[#32160B]"
              >
                <Play size={12} fill="currentColor" />
                New execution
              </button>

              <button
                type="button"
                aria-label="More options"
                className="flex h-9 w-9 items-center justify-center border border-[#302018] bg-[#0B0806] text-[#756A63] transition-colors hover:text-[#E8E2D5]"
              >
                <MoreHorizontal size={16} />
              </button>
            </div>
          </header>

          <main className="min-h-0 flex-1 overflow-y-auto px-5 py-6 sm:px-7 lg:px-9 lg:py-8">
            <div className="mb-4 flex gap-2 overflow-x-auto pb-1 lg:hidden">
              {dashboardNavigationItems.map(
                (item) => {
                  const Icon = item.icon
                  const isActive =
                    activeSection === item.id

                  return (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() =>
                        setActiveSection(item.id)
                      }
                      aria-pressed={isActive}
                      className={`flex shrink-0 items-center gap-2 border px-3 py-2 font-mono text-[7px] uppercase tracking-[0.12em] ${
                        isActive
                          ? "border-[#65301D] bg-[#1A0F0A] text-[#E7D9CC]"
                          : "border-[#2A1A14] bg-[#0D0907] text-[#716760]"
                      }`}
                    >
                      <Icon size={12} />
                      {item.label}
                    </button>
                  )
                },
              )}
            </div>

            {activeSection === "overview" ? (
              <>

            <motion.section
              initial={{ opacity: 0, y: 14 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.22, duration: 0.55 }}
              className="flex flex-col justify-between gap-4 sm:flex-row sm:items-end"
            >
              <div>
                <p className="font-mono text-[8px] uppercase tracking-[0.22em] text-[#E05A1B]">
                  Live governance overview
                </p>
                <h2 className="mt-2 font-display text-2xl font-medium tracking-[-0.045em] text-[#E8E2D5] sm:text-3xl">
                  Every agent action, governed.
                </h2>
              </div>

              <div className="flex items-center gap-2 border border-[#2D1C15] bg-[#0B0806] px-3 py-2 font-mono text-[8px] uppercase tracking-[0.14em] text-[#82766E]">
                <Clock3 size={12} />
                {updatedLabel}
              </div>
            </motion.section>

            <section className="mt-7 grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
              {dashboardStats.map((stat, index) => {
                const Icon = stat.icon;

                return (
                  <motion.article
                    key={stat.label}
                    initial={{ opacity: 0, y: 16 }}
                    animate={{ opacity: 1, y: 0 }}
                    transition={{
                      delay: 0.32 + index * 0.08,
                      duration: 0.5,
                    }}
                    className="border border-[#2C1C15] bg-[#0C0907]/92 p-4"
                  >
                    <div className="flex items-center justify-between">
                      <span className="flex h-8 w-8 items-center justify-center border border-[#4D2719] bg-[#1A0E08] text-[#D9561F]">
                        <Icon size={15} strokeWidth={1.6} />
                      </span>
                      <span className="font-mono text-[7px] uppercase tracking-[0.13em] text-[#5E554F]">
                        Live
                      </span>
                    </div>
                    <p className="mt-5 font-mono text-[8px] uppercase tracking-[0.16em] text-[#756B64]">
                      {stat.label}
                    </p>
                    <p className="mt-2 font-display text-2xl font-medium tracking-[-0.04em] text-[#E8E2D5]">
                      {stat.value}
                    </p>
                    <p className="mt-2 font-mono text-[7px] uppercase tracking-[0.12em] text-[#865239]">
                      {stat.detail}
                    </p>
                  </motion.article>
                );
              })}
            </section>

            <section className="mt-4 grid gap-4 xl:grid-cols-[1.45fr_0.75fr]">
              <motion.article
                initial={{ opacity: 0, y: 16 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ delay: 0.62, duration: 0.55 }}
                className="border border-[#2C1C15] bg-[#0C0907]/92"
              >
                <div className="flex items-center justify-between border-b border-[#2A1A14] px-4 py-4 sm:px-5">
                  <div>
                    <p className="font-display text-sm font-medium text-[#DCCFC5]">
                      Execution activity
                    </p>
                    <p className="mt-1 font-mono text-[7px] uppercase tracking-[0.15em] text-[#655B55]">
                      Requests processed over the last hour
                    </p>
                  </div>
                  <Activity size={15} className="text-[#C34819]" />
                </div>

                <div className="relative h-[230px] overflow-hidden px-4 py-5 sm:px-5">
                  <div className="absolute inset-x-5 bottom-10 top-5 flex flex-col justify-between">
                    {[0, 1, 2, 3].map((line) => (
                      <span
                        key={line}
                        className="block border-t border-dashed border-[#251813]"
                      />
                    ))}
                  </div>

                  <svg
                    viewBox="0 0 700 190"
                    className="relative h-full w-full overflow-visible"
                    preserveAspectRatio="none"
                    aria-label="Execution activity chart"
                  >
                    <defs>
                      <linearGradient
                        id="executionArea"
                        x1="0"
                        y1="0"
                        x2="0"
                        y2="1"
                      >
                        <stop
                          offset="0%"
                          stopColor="#B7410E"
                          stopOpacity="0.32"
                        />
                        <stop
                          offset="100%"
                          stopColor="#B7410E"
                          stopOpacity="0"
                        />
                      </linearGradient>
                    </defs>

                    <motion.path
                      initial={{ pathLength: 0, opacity: 0 }}
                      animate={{ pathLength: 1, opacity: 1 }}
                      transition={{
                        delay: 0.82,
                        duration: 1.25,
                        ease: [0.22, 1, 0.36, 1],
                      }}
                      d="M0 153 C48 147 65 118 107 126 C153 135 171 83 218 98 C262 112 281 55 329 70 C376 85 395 42 440 60 C487 78 509 31 550 44 C596 59 624 15 700 27 L700 190 L0 190 Z"
                      fill="url(#executionArea)"
                    />

                    <motion.path
                      initial={{ pathLength: 0 }}
                      animate={{ pathLength: 1 }}
                      transition={{
                        delay: 0.72,
                        duration: 1.35,
                        ease: [0.22, 1, 0.36, 1],
                      }}
                      d="M0 153 C48 147 65 118 107 126 C153 135 171 83 218 98 C262 112 281 55 329 70 C376 85 395 42 440 60 C487 78 509 31 550 44 C596 59 624 15 700 27"
                      fill="none"
                      stroke="#E05A1B"
                      strokeWidth="2"
                      vectorEffect="non-scaling-stroke"
                    />
                  </svg>

                  <div className="absolute bottom-4 left-5 right-5 flex justify-between font-mono text-[7px] uppercase tracking-[0.12em] text-[#4F4742]">
                    <span>17:00</span>
                    <span>17:15</span>
                    <span>17:30</span>
                    <span>17:45</span>
                    <span>Now</span>
                  </div>
                </div>
              </motion.article>

              <motion.article
                initial={{ opacity: 0, y: 16 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ delay: 0.72, duration: 0.55 }}
                className="border border-[#2C1C15] bg-[#0C0907]/92"
              >
                <div className="flex items-center justify-between border-b border-[#2A1A14] px-5 py-4">
                  <div>
                    <p className="font-display text-sm font-medium text-[#DCCFC5]">
                      Network health
                    </p>
                    <p className="mt-1 font-mono text-[7px] uppercase tracking-[0.15em] text-[#655B55]">
                      Live infrastructure status
                    </p>
                  </div>
                  <Network size={15} className="text-[#C34819]" />
                </div>

                <div className="space-y-4 p-5">
                  {networkHealthRows.map(([label, value, percent]) => (
                    <div key={String(label)}>
                      <div className="flex items-center justify-between font-mono text-[8px] uppercase tracking-[0.12em]">
                        <span className="text-[#756B64]">{label}</span>
                        <span className="text-[#C7BAB0]">{value}</span>
                      </div>
                      <div className="mt-2 h-px bg-[#241712]">
                        <motion.div
                          initial={{ width: 0 }}
                          animate={{ width: `${percent}%` }}
                          transition={{ delay: 0.95, duration: 0.85 }}
                          className="h-px bg-[#B7410E]"
                        />
                      </div>
                    </div>
                  ))}
                </div>
              </motion.article>
            </section>

            <motion.section
              initial={{ opacity: 0, y: 16 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.82, duration: 0.55 }}
              className="mt-4 border border-[#2C1C15] bg-[#0C0907]/92"
            >
              <div className="flex items-center justify-between border-b border-[#2A1A14] px-4 py-4 sm:px-5">
                <div>
                  <p className="font-display text-sm font-medium text-[#DCCFC5]">
                    Recent executions
                  </p>
                  <p className="mt-1 font-mono text-[7px] uppercase tracking-[0.15em] text-[#655B55]">
                    Latest governed tool activity
                  </p>
                </div>
                <button
                  type="button"
                  className="flex items-center gap-1.5 font-mono text-[7px] uppercase tracking-[0.15em] text-[#8D5C43] transition-colors hover:text-[#F07434]"
                >
                  View all
                  <ChevronRight size={11} />
                </button>
              </div>

              <div className="overflow-x-auto">
                <div className="min-w-[720px]">
                  <div className="grid grid-cols-[1.25fr_1fr_0.8fr_0.7fr_0.7fr_24px] border-b border-[#211610] px-5 py-3 font-mono text-[7px] uppercase tracking-[0.14em] text-[#554D48]">
                    <span>Tool</span>
                    <span>Requested by</span>
                    <span>Status</span>
                    <span>Duration</span>
                    <span>Time</span>
                    <span />
                  </div>

                  {recentExecutions.length === 0 && (
                    <div className="border-b border-[#211610] px-5 py-8 text-center font-mono text-[8px] uppercase tracking-[0.14em] text-[#5E5651]">
                      No executions yet
                    </div>
                  )}

                  {recentExecutions.map((execution, index) => (
                    <motion.div
                      key={execution.id}
                      initial={{ opacity: 0, x: -8 }}
                      animate={{ opacity: 1, x: 0 }}
                      transition={{ delay: 0.98 + index * 0.07 }}
                      className="grid grid-cols-[1.25fr_1fr_0.8fr_0.7fr_0.7fr_24px] items-center border-b border-[#211610] px-5 py-3.5 last:border-b-0"
                    >
                      <div className="flex items-center gap-2.5">
                        <span className="flex h-7 w-7 items-center justify-center border border-[#3B2117] bg-[#120C09] text-[#A74520]">
                          <ServerCog size={12} />
                        </span>
                        <span className="font-mono text-[8px] text-[#CFC2B8]">
                          {execution.tool}
                        </span>
                      </div>
                      <span className="font-mono text-[8px] text-[#776D66]">
                        {execution.agent}
                      </span>
                      <span
                        className={`font-mono text-[7px] uppercase tracking-[0.12em] ${execution.statusClass}`}
                      >
                        {execution.status}
                      </span>
                      <span className="font-mono text-[8px] text-[#756B64]">
                        {execution.duration}
                      </span>
                      <span className="font-mono text-[8px] text-[#5E5651]">
                        {execution.time}
                      </span>
                      <ChevronRight size={12} className="text-[#4F4844]" />
                    </motion.div>
                  ))}
                </div>
              </div>
            </motion.section>

              </>
            ) : activeSection === "operations" ? (
              <McpSessionObservability
                snapshot={
                  dashboardSnapshot?.mcpSessions ?? null
                }
                servers={
                  dashboardSnapshot?.servers ?? []
                }
                error={dashboardError}
                updatedAt={dashboardUpdatedAt}
                refreshing={dashboardRefreshing}
                onRefresh={() =>
                  refreshDashboard()
                }
              />
            ) : activeSection === "executions" ? (
              <ExecutionDispatchManagement
                servers={
                  dashboardSnapshot?.servers ?? []
                }
                tools={
                  dashboardSnapshot?.tools ?? []
                }
                executions={
                  dashboardSnapshot?.executions ?? []
                }
                onChanged={() =>
                  refreshDashboard()
                }
              />
            ) : activeSection === "policies" ? (
              <PolicyApprovalManagement
                policies={
                  dashboardSnapshot?.policies ?? []
                }
                servers={
                  dashboardSnapshot?.servers ?? []
                }
                tools={
                  dashboardSnapshot?.tools ?? []
                }
                executions={
                  dashboardSnapshot?.executions ?? []
                }
                onChanged={() =>
                  refreshDashboard()
                }
              />
            ) : activeSection === "mcpServers" ? (
              <McpServerManagement
                servers={
                  dashboardSnapshot?.servers ?? []
                }
                tools={
                  dashboardSnapshot?.tools ?? []
                }
                onChanged={() =>
                  refreshDashboard()
                }
              />
            ) : (
              <motion.section
                key={activeSection}
                initial={{
                  opacity: 0,
                  y: 8,
                }}
                animate={{
                  opacity: 1,
                  y: 0,
                }}
                transition={{
                  duration: 0.28,
                  ease: "easeOut",
                }}
                className="border border-[#2A1A14] bg-[#0D0907]/90"
              >
                <div className="border-b border-[#2A1A14] px-5 py-5 sm:px-6">
                  <p className="font-mono text-[7px] uppercase tracking-[0.18em] text-[#8D5C43]">
                    {activeSectionCopy.eyebrow}
                  </p>

                  <h2 className="mt-2 font-display text-xl font-semibold tracking-[-0.035em] text-[#E8E2D5]">
                    {activeSectionCopy.title}
                  </h2>

                  <p className="mt-2 max-w-xl text-sm leading-6 text-[#756B64]">
                    {activeSectionCopy.subtitle}
                  </p>
                </div>

                <div>
                  {sectionRows.length === 0 ? (
                    <div className="px-5 py-14 text-center sm:px-6">
                      <p className="font-mono text-[8px] uppercase tracking-[0.15em] text-[#6B6059]">
                        {sectionEmptyMessage}
                      </p>
                    </div>
                  ) : (
                    sectionRows.map(
                      (row, index) => (
                        <motion.div
                          key={row.id}
                          initial={{
                            opacity: 0,
                            x: -8,
                          }}
                          animate={{
                            opacity: 1,
                            x: 0,
                          }}
                          transition={{
                            delay:
                              0.05 +
                              index * 0.04,
                          }}
                          className="grid gap-2 border-b border-[#211610] px-5 py-4 last:border-b-0 sm:grid-cols-[1fr_auto] sm:items-center sm:px-6"
                        >
                          <div>
                            <p className="font-mono text-[9px] text-[#CFC2B8]">
                              {row.title}
                            </p>

                            <p className="mt-1 font-mono text-[7px] uppercase tracking-[0.12em] text-[#6F655E]">
                              {row.detail}
                            </p>
                          </div>

                          <span className="font-mono text-[7px] uppercase tracking-[0.13em] text-[#A85A35]">
                            {row.meta}
                          </span>
                        </motion.div>
                      ),
                    )
                  )}
                </div>
              </motion.section>
            )}
          </main>
        </div>
      </div>
    </motion.div>
  );
}

function App() {
  const [phase, setPhase] =
    useState<ExperiencePhase>('network')

  const [activeOutcome, setActiveOutcome] =
    useState(0)

  const [decisionConfirmed, setDecisionConfirmed] =
    useState(false)

  const beginBurst = useCallback(() => {
    setPhase((currentPhase) => {
      if (currentPhase !== 'network') {
        return currentPhase
      }

      return 'burst'
    })
  }, [])

  const showDashboard = useCallback(() => {
    setPhase('dashboard')
  }, [])

  useEffect(() => {
    if (phase !== 'burst') {
      return
    }

    const handoffTimer = window.setTimeout(() => {
      setPhase('handoff')
    }, 1820)

    return () => {
      window.clearTimeout(handoffTimer)
    }
  }, [phase])

  useEffect(() => {
    if (phase !== 'handoff') {
      return
    }

    const chamberTimer = window.setTimeout(() => {
      setPhase('clearance')
    }, 1700)

    return () => {
      window.clearTimeout(chamberTimer)
    }
  }, [phase])

  useEffect(() => {
    if (phase !== 'clearance') {
      return
    }

    setActiveOutcome(0)
    setDecisionConfirmed(false)

    const approvalTimer = window.setTimeout(() => {
      setActiveOutcome(1)
    }, 1250)

    const allowTimer = window.setTimeout(() => {
      setActiveOutcome(2)
    }, 2700)

    const confirmationTimer = window.setTimeout(() => {
      setDecisionConfirmed(true)
    }, 3700)

    return () => {
      window.clearTimeout(approvalTimer)
      window.clearTimeout(allowTimer)
      window.clearTimeout(confirmationTimer)
    }
  }, [phase])

  useEffect(() => {
    if (
      phase !== 'clearance' ||
      !decisionConfirmed
    ) {
      return
    }

    const logoTimer = window.setTimeout(() => {
      setPhase('logo')
    }, 1450)

    return () => {
      window.clearTimeout(logoTimer)
    }
  }, [phase, decisionConfirmed])

  const showCanvas =
    phase === 'network' ||
    phase === 'burst' ||
    phase === 'handoff' ||
    phase === 'clearance'

  const showDashboardLayer =
    phase === 'logo' ||
    phase === 'dashboard'

  return (
    <main className="relative h-screen w-full overflow-hidden bg-[#060505] text-[#E8E2D5]">
      {showCanvas && (
        <div className="absolute inset-0">
          <Canvas
            dpr={[1, 1.75]}
            camera={{
              position: [0, 2.2, 11.8],
              fov: 48,
              near: 0.1,
              far: 100,
            }}
            gl={{
              antialias: true,
              alpha: false,
              powerPreference: 'high-performance',
            }}
            fallback={
              <div className="flex h-full items-center justify-center bg-[#060505] font-mono text-sm uppercase tracking-[0.18em]">
                WebGL is unavailable
              </div>
            }
          >
            <Suspense fallback={null}>
              <ControlNexusScene
                phase={phase}
                activeOutcome={activeOutcome}
                confirmed={decisionConfirmed}
              />
            </Suspense>
          </Canvas>
        </div>
      )}

      <AnimatePresence>
        {phase === 'network' && (
          <SplashOverlay onBurst={beginBurst} />
        )}
      </AnimatePresence>

      <AnimatePresence mode="sync">
        {phase === 'burst' && <BurstFlash />}

        {phase === 'handoff' && (
          <BurstToClearanceBridge />
        )}
      </AnimatePresence>

      <AnimatePresence>
        {(phase === 'handoff' ||
          phase === 'clearance') && (
          <ClearanceOverlay
            activeOutcome={activeOutcome}
            confirmed={decisionConfirmed}
          />
        )}
      </AnimatePresence>

      {showDashboardLayer && (
        <div className="absolute inset-0 z-10">
          <DashboardScreen />
        </div>
      )}

      <AnimatePresence>
        {phase === 'logo' && (
          <LogoMergeTransition
            key="agentgrid-logo-transition"
            onComplete={showDashboard}
          />
        )}
      </AnimatePresence>
    </main>
  )
}

export default App
