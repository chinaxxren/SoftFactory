# Software Factory 帖子研究文档

> 来源：[@0xCodez](https://x.com/0xCodez/status/2138366337223414102)
>
> 抓取日期：2026-12-31
>
> 说明：本文档保存了帖子主体文字、引用链接和 8 张配图的本地副本，后续 Rust + GPUI 多平台软件将以此作为产品设计输入。

## 原帖全文（英文）

im begging you, apply this to your Software Factory if you realy want get a dangerous advantage over 99% of all AI devs

Lauren Tan shared 7-steps for building software factories in 2027 and its pure gold

it's a 7-setps system that sets you up with a fully autonomous team of agents and saves $20K/month:

### STEP 1 → DECIDE

most agents stop every 10 minutes to ask you something:

- "which library should I use?"
- "should I keep the old version?"
- you answer, and tomorrow they ask again

Lauren's agents check 3 short files first:

- `/design-principles` - how you choose between two good options
- `/project-goals` - what matters most and how you measure it
- `/empirical-research` - how to test an idea before you build it

if the files don't have the answer, she decides once and it goes into the files

hers aren't in pstack yet, so make your own. paste this:

> Interview me until you can write three one-page skills: design-principles (tradeoffs, defaults, things that must never happen), project-goals (priorities and how we measure each one), empirical-research (how to test an idea before we build it). Ask, don't guess.

then take the skills she already shared:

- **pstack** - 60 of them, start with `/poteto-mode`  
  [cursor/plugins](https://github.com/cursor/plugins)
- **how** - explains old code before anyone touches it  
  [poteto/how](https://github.com/poteto/how)

### STEP 2 → ENFORCE

a rule in a prompt gets forgotten. a rule in a test doesn't

- you write "never do X" in your agent file
- it works for two days
- then the file gets long and the agent misses it

so she keeps very few rules in text. the rest is checked by code. paste this:

> Read every rule in our agent files. If a type, a lint rule or a test can enforce it, write that check and delete the text. Then plant 5 bugs on purpose and show me which checks catch them.

one tool for each kind of bug:

- **oxc** - a very fast linter for your own rules  
  [oxc-project/oxc](https://github.com/oxc-project/oxc)
- **stryker** - plants bugs to see if your tests notice  
  [stryker-mutator/stryker-js](https://github.com/stryker-mutator/stryker-js)
- **turmoil** - breaks the network on purpose and replays the crash (for Rust)  
  [tokio-rs/turmoil](https://github.com/tokio-rs/turmoil)
- **TLA+** - checks every order things can happen in  
  [tlaplus/tlaplus](https://github.com/tlaplus/tlaplus)
- **Lean** - proves the logic is right for every input  
  [leanprover/lean4](https://github.com/leanprover/lean4)

start with the first two. the last two are only for things that can never break, like payments

### STEP 3 → SPLIT

an agent that reviews its own code always likes it

- 2 builders do the same task and can't see each other
- 2 reviewers get both results and don't know who wrote what
- all 4 run on different models
- only a bug you can reproduce blocks the work
- 2 rounds max, or they argue all night

paste this:

> Give this task to 2 builders who can't see each other's work. Then give both results to 2 reviewers on different models, without names. Block only on a bug you can reproduce. 2 rounds max.

- **noodle** - runs a team of agents from skill files  
  [poteto/noodle](https://github.com/poteto/noodle)
- **verification-skill-example** - a map of everything a user can do in your app  
  [poteto/verification-skill-example](https://github.com/poteto/verification-skill-example)
- **Playwright** - clicks through that map like a user  
  [microsoft/playwright](https://github.com/microsoft/playwright)
- **Bombadil** - clicks at random until something breaks  
  [antithesishq/bombadil](https://github.com/antithesishq/bombadil)

### STEP 4 → LAND

67,223 agents in one week, and only one bot can write to main. she calls it Lander

- it takes 3 changes or fewer at a time
- Linux, macOS and Windows all have to pass
- something is red? it splits the group in half until it finds the bad one
- the bad one goes back to the builder, the rest still land

227 broken changes were stopped this way in one week. paste this:

> You are Lander, the only writer to main. Take 3 changes or fewer at a time and test that exact commit on Linux, macOS and Windows. If it fails, bisect, send the broken one back and land the rest.

slow checks will kill this step. hers took 22 minutes, now a re-run on the same code takes 2:38

- **hyperfine** - measures speed before and after  
  [sharkdp/hyperfine](https://github.com/sharkdp/hyperfine)
- **bors** - the merge queue behind the Rust compiler, good one to learn from  
  [rust-lang/bors](https://github.com/rust-lang/bors)

### STEP 5 → IMPROVE

everyone adds rules for agents. almost nobody checks if they help

- something annoyed you today? change one rule
- run the old and the new version on the same tasks
- the judge doesn't know which is which
- better - keep it. no difference - delete it

paste this at the end of the day:

> Turn today's biggest annoyance into one skill edit. Run the old and new version on the same tasks without telling the agents or the judge which is which. Keep the edit only if it wins.

- **promptfoo** - runs the A/B test for you  
  [promptfoo/promptfoo](https://github.com/promptfoo/promptfoo)
- **brainmaxxing** - keeps the lessons after the chat is closed  
  [poteto/brainmaxxing](https://github.com/poteto/brainmaxxing)

### THE RESULTS

one week of her new project:

- 5,386 commits on main
- 3 rolled back
- 188 commits in the busiest hour
- 952 bug and security fixes
- 22:18 → 2:38 to re-run all checks

send this setup to any agentic system you are working with and ask it to build your own Software Factory

the full factory is drawn in the 8 slides below ↓

## 设计落地拆解

本项目将帖子里的 5 个核心动作做成一个本地、多平台 Rust + GPUI 桌面应用：

1. **Decide**：项目原则、目标、经验研究文档作为决策记忆，减少重复追问。
2. **Enforce**：把规则转成 lint / test / mutation / contract 检查，并展示证据。
3. **Split**：同一工单交给两个独立 builder，再由两个匿名 reviewer 交叉审查，最多两轮。
4. **Land**：唯一合并入口，批次不超过 3 个变更，Windows / macOS / Linux 门禁全部通过后才落地。
5. **Improve**：对规则做 A/B 实验，只保留可验证带来收益的改动。

## 本地媒体

| 幻灯片 | 文件 |
|---|---|
| 1 | [media/post-1.jpg](media/post-1.jpg) |
| 2 | [media/post-2.jpg](media/post-2.jpg) |
| 3 | [media/post-3.jpg](media/post-3.jpg) |
| 4 | [media/post-4.jpg](media/post-4.jpg) |
| 5 | [media/post-5.jpg](media/post-5.jpg) |
| 6 | [media/post-6.jpg](media/post-6.jpg) |
| 7 | [media/post-7.jpg](media/post-7.jpg) |
| 8 | [media/post-8.jpg](media/post-8.jpg) |

## 关联帖子

- [Movez: How to Build a Software Factory with GPT-6.3 Astra and agent37 overnight](https://x.com/0xMovez/status/2133566261262995619)

## 备注

- X 页面在未登录状态下仍能读取帖子主体和 8 张配图；本地副本用于研究和开发，不用于重新发布。
- 图片按原帖 `pbs.twimg.com` 媒体地址下载为本地 JPG，便于后续在应用中做“原始资料”查看。
