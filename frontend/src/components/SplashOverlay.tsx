import {
  AnimatePresence,
  motion,
} from 'motion/react'
import {
  Activity,
  Check,
  ChevronRight,
  LockKeyhole,
  Radar,
  ServerCog,
  type LucideIcon,
} from 'lucide-react'
import {
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react'

type SplashOverlayProps = {
  onBurst: () => void
}

type SplashScene = {
  eyebrow: string
  headline: string
  detail: string
  description: string
  technicalLine: string
  status: string
  icon: LucideIcon
}

const SCENE_DURATION = 4300
const FINAL_SCENE_HOLD = 3000

const HEADING_SHADOW = `
  0 3px 18px rgba(0, 0, 0, 0.74),
  0 1px 4px rgba(0, 0, 0, 0.9),
  0 0 22px rgba(255, 120, 47, 0.08)
`

const BODY_SHADOW = `
  0 2px 8px rgba(0, 0, 0, 0.88),
  0 1px 2px rgba(0, 0, 0, 0.95)
`

const LABEL_SHADOW = `
  0 1px 6px rgba(0, 0, 0, 0.95),
  0 0 10px rgba(0, 0, 0, 0.45)
`

const splashScenes: SplashScene[] = [
  {
    eyebrow: 'AgentGrid control nexus',
    headline: 'Control',
    detail: 'Agent network initialized',
    description:
      'Every connected agent enters a governed execution environment.',
    technicalLine:
      'SYSTEM_BOOT // NEXUS_INITIALIZED',
    status: 'CONTROL PLANE ONLINE',
    icon: Radar,
  },
  {
    eyebrow: 'Incoming tool request',
    headline: 'Request',
    detail: 'External invocation detected',
    description:
      'A connected agent has requested permission to invoke an MCP tool.',
    technicalLine:
      'get_forecast({"city":"Warsaw"})',
    status: 'REQUEST QUEUED',
    icon: Activity,
  },
  {
    eyebrow: 'Validation checkpoint',
    headline: 'Validating',
    detail:
      'Schema and permissions inspection',
    description:
      'AgentGrid checks the schema, server identity, permissions and supplied arguments.',
    technicalLine:
      'SCHEMA_VALID // SERVER_VERIFIED // RISK_LOW',
    status: 'POLICY CHECK',
    icon: LockKeyhole,
  },
  {
    eyebrow: 'Policy decision',
    headline: 'Authorized',
    detail:
      'Deterministic policy outcome: allow',
    description:
      'The request satisfies the active policy and does not require human approval.',
    technicalLine:
      'DECISION: ALLOW // RULE: READ_ONLY_VERIFIED',
    status: 'DISPATCHING',
    icon: ServerCog,
  },
  {
    eyebrow: 'Execution trace secured',
    headline: 'Succeeded',
    detail:
      'Result persisted and trace completed',
    description:
      'The result has been returned and connected to a complete operational trace.',
    technicalLine:
      'TRACE_ID: AG-01K47W // DURATION: 184MS',
    status: 'SUCCEEDED',
    icon: Check,
  },
]

function SplashOverlay({
  onBurst,
}: SplashOverlayProps) {
  const [
    sceneIndex,
    setSceneIndex,
  ] = useState(0)

  const [
    skipVisible,
    setSkipVisible,
  ] = useState(false)

  const burstStarted = useRef(false)

  const scene = splashScenes[sceneIndex]
  const Icon = scene.icon

  const beginBurst = useCallback(() => {
    if (burstStarted.current) {
      return
    }

    burstStarted.current = true
    onBurst()
  }, [onBurst])

  useEffect(() => {
    const skipTimer =
      window.setTimeout(() => {
        setSkipVisible(true)
      }, 1400)

    return () => {
      window.clearTimeout(skipTimer)
    }
  }, [])

  useEffect(() => {
    const isFinalScene =
      sceneIndex ===
      splashScenes.length - 1

    if (isFinalScene) {
      const burstTimer =
        window.setTimeout(() => {
          beginBurst()
        }, FINAL_SCENE_HOLD)

      return () => {
        window.clearTimeout(
          burstTimer,
        )
      }
    }

    const nextSceneTimer =
      window.setTimeout(() => {
        setSceneIndex(
          (currentScene) =>
            Math.min(
              currentScene + 1,
              splashScenes.length - 1,
            ),
        )
      }, SCENE_DURATION)

    return () => {
      window.clearTimeout(
        nextSceneTimer,
      )
    }
  }, [
    beginBurst,
    sceneIndex,
  ])

  useEffect(() => {
    const handleKeyboardSkip = (
      event: KeyboardEvent,
    ) => {
      if (event.key === 'Escape') {
        beginBurst()
      }
    }

    window.addEventListener(
      'keydown',
      handleKeyboardSkip,
    )

    return () => {
      window.removeEventListener(
        'keydown',
        handleKeyboardSkip,
      )
    }
  }, [beginBurst])

  return (
    <motion.div
      initial={{
        opacity: 0,
      }}
      animate={{
        opacity: 1,
      }}
      exit={{
        opacity: 0,
      }}
      transition={{
        duration: 0.3,
      }}
      className="
        pointer-events-none
        absolute
        inset-0
        z-10
        overflow-hidden
      "
    >
      {/* Warm light aura — it brightens rather than darkens */}
      <motion.div
        aria-hidden="true"
        animate={{
          opacity: [
            0.25,
            0.48,
            0.25,
          ],
          scale: [
            0.96,
            1.05,
            0.96,
          ],
        }}
        transition={{
          duration: 5,
          repeat: Infinity,
          ease: 'easeInOut',
        }}
        className="
          absolute
          -bottom-[18%]
          -left-[22%]
          h-[82%]
          w-[85%]
          rounded-full
          bg-[radial-gradient(ellipse_at_center,rgba(255,115,42,0.12)_0%,rgba(217,72,18,0.055)_38%,transparent_72%)]
          blur-2xl
        "
      />

      {/* Thin cinematic guide line */}
      <motion.div
        aria-hidden="true"
        initial={{
          scaleX: 0,
          opacity: 0,
        }}
        animate={{
          scaleX: 1,
          opacity: 0.42,
        }}
        transition={{
          delay: 0.4,
          duration: 1.4,
          ease: [0.22, 1, 0.36, 1],
        }}
        className="
          absolute
          bottom-[69px]
          left-0
          h-px
          w-[46%]
          origin-left
          bg-gradient-to-r
          from-transparent
          via-[#C94B18]
          to-transparent
          sm:bottom-[79px]
          lg:bottom-[85px]
        "
      />

      <header
        className="
          absolute
          left-0
          right-0
          top-0
          flex
          items-start
          justify-between
          px-5
          py-5
          sm:px-8
          sm:py-7
          lg:px-10
        "
      >
        <div>
          <p
            style={{
              textShadow: BODY_SHADOW,
            }}
            className="
              font-display
              text-sm
              font-bold
              uppercase
              tracking-[0.3em]
              text-[#FFF9F1]
              sm:text-base
            "
          >
            AgentGrid
          </p>

          <p
            style={{
              textShadow: LABEL_SHADOW,
            }}
            className="
              mt-2
              font-mono
              text-[8px]
              font-medium
              uppercase
              tracking-[0.25em]
              text-[#C9BEB4]
              sm:text-[9px]
            "
          >
            3D execution control system
          </p>
        </div>

        <div
          className="
            flex
            items-center
            gap-3
            border
            border-[#773118]/80
            bg-[#160B07]/20
            px-3
            py-2
            backdrop-blur-[2px]
          "
        >
          <span className="relative flex h-1.5 w-1.5">
            <span
              className="
                absolute
                inline-flex
                h-full
                w-full
                animate-ping
                bg-[#F46A28]
                opacity-50
              "
            />

            <span
              className="
                relative
                inline-flex
                h-1.5
                w-1.5
                bg-[#F46A28]
                shadow-[0_0_10px_rgba(244,106,40,0.8)]
              "
            />
          </span>

          <span
            style={{
              textShadow: LABEL_SHADOW,
            }}
            className="
              font-mono
              text-[8px]
              font-semibold
              uppercase
              tracking-[0.18em]
              text-[#E2D8CF]
              sm:text-[9px]
            "
          >
            {scene.status}
          </span>
        </div>
      </header>

      <AnimatePresence mode="wait">
        <motion.section
          key={sceneIndex}
          role="status"
          aria-live="polite"
          initial={{
            opacity: 0,
            y: 22,
            filter: 'blur(7px)',
          }}
          animate={{
            opacity: 1,
            y: 0,
            filter: 'blur(0px)',
          }}
          exit={{
            opacity: 0,
            y: -14,
            filter: 'blur(5px)',
          }}
          transition={{
            duration: 0.6,
            ease: [
              0.22,
              1,
              0.36,
              1,
            ],
          }}
          className="
            absolute
            bottom-[72px]
            left-0
            w-full
            max-w-[38rem]
            px-5
            sm:bottom-[82px]
            sm:px-8
            lg:bottom-[88px]
            lg:max-w-[43rem]
            lg:px-10
          "
        >
          {/* Orange left accent */}
          <motion.div
            initial={{
              scaleY: 0,
            }}
            animate={{
              scaleY: 1,
            }}
            transition={{
              delay: 0.15,
              duration: 0.75,
              ease: [0.22, 1, 0.36, 1],
            }}
            className="
              absolute
              bottom-0
              left-5
              top-0
              w-px
              origin-bottom
              bg-gradient-to-b
              from-transparent
              via-[#D94F18]
              to-transparent
              opacity-55
              sm:left-8
              lg:left-10
            "
          />

          <div className="pl-5 sm:pl-6">
            <div className="mb-4 flex items-center gap-3">
              <div
                className="
                  flex
                  h-8
                  w-8
                  shrink-0
                  items-center
                  justify-center
                  border
                  border-[#B5471B]
                  bg-[#D94F18]/5
                  text-[#FF712E]
                  shadow-[0_0_20px_rgba(217,79,24,0.15)]
                "
              >
                <Icon
                  size={14}
                  strokeWidth={2.1}
                />
              </div>

              <p
                style={{
                  textShadow: LABEL_SHADOW,
                }}
                className="
                  font-mono
                  text-[9px]
                  font-semibold
                  uppercase
                  tracking-[0.24em]
                  text-[#FF712E]
                  sm:text-[10px]
                "
              >
                {scene.eyebrow}
              </p>
            </div>

            <motion.h1
              initial={{
                backgroundPosition:
                  '180% 50%',
              }}
              animate={{
                backgroundPosition:
                  '-40% 50%',
              }}
              transition={{
                duration: 2.2,
                delay: 0.15,
                ease: 'easeOut',
              }}
              style={{
                textShadow: HEADING_SHADOW,
                backgroundSize:
                  '220% 100%',
                WebkitBackgroundClip:
                  'text',
                WebkitTextFillColor:
                  'transparent',
                backgroundClip: 'text',
              }}
              className="
                bg-gradient-to-r
                from-[#FFFDF8]
                via-[#FFF8EE]
                to-[#CFC2B7]
                font-display
                text-[3.1rem]
                font-bold
                uppercase
                leading-[0.84]
                tracking-[-0.068em]
                sm:text-[4.15rem]
                lg:text-[5.25rem]
              "
            >
              {scene.headline}
            </motion.h1>

            <p
              style={{
                textShadow: LABEL_SHADOW,
              }}
              className="
                mt-4
                font-mono
                text-[9px]
                font-semibold
                uppercase
                tracking-[0.22em]
                text-[#FF6826]
                sm:text-[10px]
              "
            >
              {scene.detail}
            </p>

            <p
              style={{
                textShadow: BODY_SHADOW,
              }}
              className="
                mt-6
                max-w-[35rem]
                font-display
                text-[13px]
                font-medium
                leading-[1.65]
                tracking-[-0.01em]
                text-[#E8E0D8]
                sm:text-[15px]
                sm:leading-[1.7]
                lg:text-base
              "
            >
              {scene.description}
            </p>

            <div
              className="
                mt-5
                flex
                max-w-[36rem]
                items-center
                gap-3
              "
            >
              <span
                className="
                  h-px
                  w-8
                  shrink-0
                  bg-[#F25E20]
                  shadow-[0_0_8px_rgba(242,94,32,0.55)]
                "
              />

              <ChevronRight
                size={13}
                strokeWidth={2.2}
                className="
                  shrink-0
                  text-[#FF712E]
                  drop-shadow-[0_0_7px_rgba(255,113,46,0.45)]
                "
              />

              <p
                style={{
                  textShadow: LABEL_SHADOW,
                }}
                className="
                  break-all
                  font-mono
                  text-[8px]
                  font-semibold
                  uppercase
                  tracking-[0.16em]
                  text-[#D8CDC4]
                  sm:text-[9px]
                "
              >
                {scene.technicalLine}
              </p>
            </div>
          </div>
        </motion.section>
      </AnimatePresence>

      <footer
        className="
          absolute
          bottom-0
          left-0
          right-0
          px-5
          pb-5
          sm:px-8
          sm:pb-7
          lg:px-10
        "
      >
        <div className="flex items-center gap-5">
          <div
            className="
              relative
              flex
              flex-1
              items-center
              justify-between
            "
          >
            <div
              aria-hidden="true"
              className="
                absolute
                left-0
                right-0
                top-1/2
                h-px
                -translate-y-1/2
                bg-[#63301F]/60
              "
            />

            <motion.div
              aria-hidden="true"
              initial={false}
              animate={{
                width: `${
                  (sceneIndex /
                    (splashScenes.length -
                      1)) *
                  100
                }%`,
              }}
              transition={{
                duration: 0.55,
                ease: [
                  0.22,
                  1,
                  0.36,
                  1,
                ],
              }}
              className="
                absolute
                left-0
                top-1/2
                h-px
                origin-left
                -translate-y-1/2
                bg-[#ED5D20]
                shadow-[0_0_10px_rgba(237,93,32,0.55)]
              "
            />

            {splashScenes.map(
              (item, index) => {
                const isActive =
                  index === sceneIndex

                const isComplete =
                  index < sceneIndex

                return (
                  <div
                    key={item.status}
                    className="
                      relative
                      z-10
                      flex
                      flex-col
                      items-center
                    "
                  >
                    <motion.span
                      animate={{
                        scale: isActive
                          ? 1.45
                          : 1,
                        backgroundColor:
                          isActive ||
                          isComplete
                            ? '#ED5D20'
                            : '#63301F',
                        borderColor:
                          isActive
                            ? '#FFF9F1'
                            : '#8C4328',
                        boxShadow: isActive
                          ? '0 0 16px rgba(237,93,32,0.65)'
                          : '0 0 0 rgba(0,0,0,0)',
                      }}
                      transition={{
                        duration: 0.35,
                      }}
                      className="
                        block
                        h-2
                        w-2
                        border
                      "
                    />

                    <span
                      style={{
                        textShadow:
                          LABEL_SHADOW,
                      }}
                      className={`
                        absolute
                        top-4
                        hidden
                        whitespace-nowrap
                        font-mono
                        text-[7px]
                        font-semibold
                        uppercase
                        tracking-[0.14em]
                        transition-colors
                        duration-300
                        xl:block
                        ${
                          isActive
                            ? 'text-[#E7DDD4]'
                            : 'text-[#76675E]'
                        }
                      `}
                    >
                      {item.status}
                    </span>
                  </div>
                )
              },
            )}
          </div>

          <p
            style={{
              textShadow: LABEL_SHADOW,
            }}
            className="
              shrink-0
              font-mono
              text-[8px]
              font-semibold
              tracking-[0.18em]
              text-[#C2B7AE]
              sm:text-[9px]
            "
          >
            {String(
              sceneIndex + 1,
            ).padStart(2, '0')}
            {' / '}
            {String(
              splashScenes.length,
            ).padStart(2, '0')}
          </p>

          <AnimatePresence>
            {skipVisible && (
              <motion.button
                type="button"
                initial={{
                  opacity: 0,
                }}
                animate={{
                  opacity: 1,
                }}
                exit={{
                  opacity: 0,
                }}
                onClick={beginBurst}
                style={{
                  textShadow: LABEL_SHADOW,
                }}
                className="
                  pointer-events-auto
                  shrink-0
                  font-mono
                  text-[8px]
                  font-semibold
                  uppercase
                  tracking-[0.18em]
                  text-[#B8ABA1]
                  transition-colors
                  duration-300
                  hover:text-[#FFF9F1]
                  focus-visible:text-[#FFF9F1]
                  sm:text-[9px]
                "
              >
                Skip intro
              </motion.button>
            )}
          </AnimatePresence>
        </div>
      </footer>
    </motion.div>
  )
}

export default SplashOverlay