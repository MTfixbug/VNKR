#!/usr/bin/env python3
"""Build compact Sorted Front-Coded Block Dictionary (`en_dict_data.bin`) for VNKR v1.9.0.

Format (little-endian, zero unsafe / zero heap lookup in Rust):
  Header (16 bytes):
    magic:       b"VKFD" (4 bytes)
    version:     u32 = 1
    word_count:  u32
    block_count: u32  (BLOCK_SIZE = 32 words per block)
  Block index table (block_count * 4 bytes):
    offsets[i]: u32 byte offset into `data` section from start of file
  Data section:
    For each block:
      count: u8 (1..=32)
      For each word in block (sorted ASCII lowercase):
        prefix_len: u8 (shared prefix bytes with previous word in block; 0 for first word)
        suffix_len: u8
        suffix: [u8; suffix_len]
"""

from __future__ import annotations

import pathlib
import re
import struct

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT_PATH = ROOT / "crates" / "viet-engine" / "src" / "en_dict_data.bin"
BLOCK_SIZE = 32


def extract_quoted_words(path: pathlib.Path, const_names: list[str]) -> set[str]:
    text = path.read_text(encoding="utf-8")
    words: set[str] = set()
    for name in const_names:
        m = re.search(rf"const\s+{name}\s*:\s*&\[&str\]\s*=\s*&\[(.*?)\];", text, re.S)
        if not m:
            continue
        for w in re.findall(r'"([a-zA-Z]+)"', m.group(1)):
            wl = w.lower()
            if 2 <= len(wl) <= 48 and wl.isascii() and wl.isalpha():
                words.add(wl)
    return words


def load_system_or_curated_words() -> set[str]:
    # Curated core English + Enterprise Infrastructure / Dev / SysAdmin / Networking / Storage / Cloud lexicon
    # Guarantees reproducible builds on Windows/Linux CI without external downloads.
    raw = """
    a ability able about above abroad absence absent absolute absolutely absorb abstract abuse academic
    accept acceptable acceptance access accessible accident accidentally accommodate accommodation
    accompany accomplish accordance according accordingly account accountability accounting accuracy
    accurate accurately accuse achieve achievement acid acknowledge acquire acquisition across act
    action active actively activist activity actor actress actual actually ad adapt adaptation add
    addition additional additionally address adequate adjust adjustment administer administration
    administrative administrator admire admission admit adopt adoption adult advance advanced advantage
    adventure advertise advertisement advice advise adviser advocate aesthetic affair affect afford
    afraid african after afternoon afterward again against age agency agenda agent aggressive ago agree
    agreed agreement agricultural agriculture ahead aid aide aim air aircraft airline airport alarm
    album alcohol alert algorithm alias align aligned alignment alive all alliance allocation allow
    allowed allowance ally almost alone along alongside already also alter alternative although always
    amateur amazing ambassador ambient ambiguity ambiguous amend amendment america american among
    amount ample analysis analyst analyze ancestor ancient and anger angle angry animal anniversary
    announce announcement annual annually anonymous another answer anticipate anxiety anxious any
    anybody anymore anyone anything anyway anywhere apart apartment apologize apology app apparent
    apparently appeal appear appearance apple applicable application apply appoint appointment
    appreciate appreciation approach appropriate approval approve approximately april arch architect
    architecture archive area arena argue argument arise arm armed armor army around arrange
    arrangement array arrest arrival arrive arrow art article articulate artifact artificial artist
    artistic as ascii ash aside ask asleep aspect assault assert assertion assess assessment asset
    assign assignment assist assistance assistant associate associated association assume assumption
    assure asymmetric async asynchronous at athlete athletic atmosphere atom attach attachment attack
    attempt attend attendance attention attitude attorney attract attraction attractive attribute audit
    auditor august aunt author authority authorize auto automate automated automation autonomous
    autumn availability available avenue average avoid await awake award aware awareness away awesome
    awful axis azure baby back backbone backend background backlog backup backward bad badge badly bag
    bake balance balanced ball balloon ballot ban band bandwidth bank banker banking bankruptcy banner
    bar bare barely bargain barrel barrier base based baseline basement basic basically basis basket
    batch bath bathroom battery battle bay be beach beam bean bear beard beast beat beautiful beauty
    because become bed bedroom bee beef been beer before beg begin beginning behalf behave behavior
    behind being belief believe bell belong below belt bench benchmark bend beneath benefit beside
    besides best bet beta better between beyond bias bible bicycle bid big bike bill billion bin
    binary bind binding bio biological bird birth birthday bit bitcoin bitmap bitwise black blade
    blame blank blanket blast blend bless blind blink block blockchain blocked blog blogger blood blow
    blue blueprint bluetooth board boat body bold bolt bomb bond bone bonus book bookmark boolean
    boom boost boot border bore boring born borrow boss both bother bottle bottom bounce bound
    boundary bowl box boy boyfriend brain brake branch brand brave bread break breakdown breakfast
    breast breath breathe breed bridge brief briefly bright brilliant bring broad broadcast broken
    bronze brook brother brown brush bubble bucket budget buffer bug build builder building bulk
    bullet bundle burden bureau burn burst bury bus bush business busy but butter button buy buyer
    bypass byte bytes cab cabin cabinet cable cache cached caching calculate calculation calculator
    calendar call callback caller calm camera camp campaign campus can cancel cancellation cancer
    candidate candle candy canvas cap capability capable capacity cape capital capsule captain capture
    car carbon card care career careful carefully careless cargo carpet carrier carry cart cartoon
    carve case cash casino cast castle casual cat catalog catch category cater catholic cause caution
    cave cease ceiling celebrate celebration celebrity cell cellular cement cemetery census center
    central century ceramic ceremony certain certainly certificate certification certified certify chain
    chair chairman challenge chamber champion championship chance change changelog channel chaos
    chapter char character characteristic characterize charge charity charm chart charter chase chat
    cheap cheat check checkbox checklist checkout checkpoint cheese chef chemical chemistry chest
    chew chicken chief child childhood chimney chin chip chocolate choice choose chop chorus chosen
    christmas chrome chromium chronic chronicle chunk church cidr cigarette cinema circle circuit
    circular circumstance cite citizen city civic civil civilian claim clamp clarify clarity clash
    class classic classical classification classify classroom clause clay clean cleaner cleanup clear
    clearly clerk clever click client cliff climate climb clinic clinical clip clipboard clock clone
    close closed closely closer closet closure cloth clothes clothing cloud cloudflare cluster coach
    coal coalition coast coat code codebase codec coder coding coffee cognitive coherent coil coin
    coincide cold collapse collar colleague collect collection collective collector college collision
    colony color colored colorful column comb combat combination combine combined combo come comedy
    comfort comfortable comic command commander comment commerce commercial commission commit commitment
    committee commodity common commonly communicate communication community compact companion company
    comparable compare comparison compartment compass compel compensate compensation compete competent
    competition competitive competitor compile compiler complain complaint complement complete completely
    completion complex complexity compliance compliant complicate complicated component compose
    composed composite composition compound comprehensive compress compressed compression comprise
    compromise compute computer computing conceal concede conceive concentrate concentration concept
    conception concern concerned concerning concert conclude conclusion concrete condemn condition
    conditional conduct conference confess confidence confident confidential configuration configure
    configured confirm confirmation conflict conform confront confuse confusion congratulate congress
    connect connected connection connectivity connector conquer conscience conscious consciousness
    consensus consent consequence conservative consider considerable considerably consideration
    consist consistent consistently console consolidate constant constantly constitute constitution
    constraint construct construction consult consultant consultation consume consumer consumption
    contact contain container contamination contemporary content contention contest context continent
    continue continued continuing continuous contract contractor contradiction contrary contrast
    contribute contribution contributor control controller controversy convenience convenient convention
    conventional conversation convert converter convey convince cook cookie cooking cool cooler
    cooperate cooperation coordinate coordination coordinator cop cope copy copyright cord core
    corn corner corporate corporation correct correction correctly correlate correlation correspond
    correspondence correspondent corridor corrupt corruption cost costly costume cottage cotton couch
    could council counsel counseling counselor count counter counterpart countless country county
    couple courage course court cousin cover coverage cow crack craft crash crawl crazy cream create
    creation creative creativity creator creature credential credibility credit crew crime criminal
    crisis crisp criteria criterion critic critical criticism criticize crop cross crowd crown
    crucial crude cruel cruise crush cry crystal cube cubic cultural culture cup curb cure curiosity
    curious curl currency current currently curriculum curse curtain curve cushion custom customer
    customize cut cute cycle cylinder daemon daily damage damp dance danger dangerous dare dark
    darkness darling dash dashboard data database datagram dataset datastore date daughter dawn day
    dead deadline deadly deal dealer dear death debate debt debug debugger debugging decade decay
    deceive december decent decide decision deck declaration declare decline decode decoder decompose
    decorate decoration decrease decrypt decryption dedicate dedicated dedication deep deeply default
    defeat defect defend defender defense defensive deficiency deficit define definitely definition
    degrade degree delay delegate delegation delete deleted deletion deliberate delicate delicious
    delight deliver delivery demand democracy democrat democratic demonstrate demonstration denial
    dense density deny depart department departure depend dependence dependent dependency depict deploy
    deployment deposit depress depression depth deputy derive descend describe description desert
    deserve design designate designer desire desk desktop desperate despite destination destroy
    destruction detach detail detailed detect detection detector determine deterministic develop
    developer development device devil devise devote dialogue diary dictionary die diesel diet differ
    difference different differently difficult difficulty dig digest digit digital dignity dilemma
    dimension diminish dining dinner dip diploma diplomat diplomatic direct direction directly
    director directory dirty disability disable disabled disagree disappear disappointment disaster
    disc discard discipline disclose disclosure discount discourage discover discovery discrete
    discretion discriminate discrimination discuss discussion disease dish disk dislike dismiss
    disorder dispatch display dispute disrupt disruption distance distant distinct distinction
    distinguish distribute distributed distribution distributor district disturb dive diverse diversity
    divide dividend division divorce dna doc docker docs doctor doctrine document documentation
    dollar dolphin domain domestic dominant dominate donate donation done donor door doorbell dose
    dot double doubt down download downstream downward dozen draft drag drain drama dramatic
    dramatically draw drawer drawing dream dress drift drill drink drive driver driving drop droplet
    dropdown drown drug drum drunk dry dual duck due dull dumb dump duplicate durable duration during
    dust duty dvd dynamic dynamically each eager eagle ear early earn earnings earth earthquake ease
    easily east eastern easy eat echo ecological economics economist economy edge edit edition editor
    educate education educational educator effect effective effectively efficiency efficient effort
    egg ego eight eighteen eighth eighty either elaborate elastic elbow elder elect election electric
    electrical electricity electron electronic electronics elegant element elementary elephant elevate
    elevated elevation elevator eleven eligible eliminate elite else elsewhere email embed embedded
    embrace emerge emergency emission emit emotion emotional emphasis emphasize empire employ
    employee employer employment empower empty enable enabled enclosure encode encoder encoding
    encounter encourage encryption end endpoint endure enemy energy enforce enforcement engage
    engagement engine engineer engineering enhance enhancement enjoy enormous enough ensure enter
    enterprise entertain entertainment enthusiasm entire entirely entity entrance entry envelope
    environment environmental env episodic epoch equal equality equally equation equip equipment
    equivalent era erase error escape especially essay essence essential essentially establish
    establishment estate estimate estimation etc eternal ethernet ethic ethical ethnic evacuate
    evaluate evaluation evaporate even evening event eventually ever every everybody everyday
    everyone everything everywhere evidence evident evil evoke evolution evolve exact exactly
    exaggerate exam examination examine example exceed excellent except exception exceptional excess
    excessive exchange excite excitement exciting exclude exclusion exclusive exclusively excuse
    executable execute execution executive exercise exhaust exhibit exhibition exist existence
    existing exit exotic expand expansion expect expectation expedition expense expensive experience
    experiment experimental expert expertise explain explanation explicit explicitly explode exploit
    explore exploration explosion export expose exposure express expression extend extended extension
    extensive extent external extra extract extraction extraordinary extreme extremely eye fabric
    face facilitate facility fact factor factory faculty fade fail failed failing failover failure
    fair fairly fairness faith fake fall false fame familiar family famous fan fancy fantastic
    fantasy far farm farmer farming fashion fast fat fatal fate fault faultless favor favorable
    favorite fear feasible feather feature february federal federation fee feed feedback feeder
    feel feeling fellow female fence ferry festival fetch fever few fiber fiction field fifteen
    fifth fifty fight fighter figure file filename filesystem fill film filter final finally finance
    financial find finding fine finger finish finite fire firewall firmware first fiscal fish fist
    fit fitness five fix fixed fixture flag flame flash flat flavor flaw flee fleet flesh flex
    flexible flight float flood floor flow flower fluid flush fly foam focus fog fold folder folk
    follow follower following font food fool foot football for forbid force forecast forehead foreign
    forest forever forge forget forgive fork form formal format formation former formula forth
    fortigate fortinet fortnight fortune forty forum forward foster found foundation founder fountain
    four fourteen fourth fraction fragile fragment frame framework franchise frankly fraud free
    freedom freeze freight french frequency frequent frequently fresh friction friday friend
    friendly friendship frighten frog from front frontier frost frozen fruit frustrate frustration
    fuel fulfill full fully fun function functional functionality fund fundamental funding funeral
    funny fur furniture furthermore fury fuse fusion future gadget gain galaxy gallery game gaming
    gang gap garage garden garlic gas gate gateway gather gauge gay gaze gear gender gene general
    generally generate generation generic generous genetic genius gentle gently genuine geographic
    geography gesture get ghost giant gift gif gigabyte girl girlfriend give given glad glance glass
    glide glimpse global globally globe glory glove glow glue gmail goal goat god gold golden golf
    good goodbye goods gorgeous governance govern government governor grab grace grade gradually
    graduate grain grammar grand grandfather grandmother grant graphic graphics grasp grass grateful
    grave gravity gray great greatest greatly green greet grid grief grill grin grip grocery gross
    ground group grow growth guarantee guard guardian guess guest guidance guide guideline guilty
    guitar gulf gun gut guy habit habitat hack hacker hair half hall hallway halt hammer hand
    handle handler handful handle hang happen happily happiness happy harbor hard harden hardened
    hardly hardware harm harmful harmony harsh harvest has hash hashtag hat hate haul have hazard
    headache header headline headquarters heal health healthy heap hear hearing heart heat heaven
    heavily heavy heel height helicopter hello helmet help helpful helping helpless hemisphere hence
    her herb here heritage hero heroic hesitate hey hidden hide hierarchy high highlight highly
    highway hill him himself hint hip hire his historian historic historical history hit hive hockey
    hold holder hole holiday hollow holy home homepage homeland homeless homework honest honestly
    honey honor hook hope hopeful hopefully horizon horizontal horn horrible horror horse hospital
    host hostname hosting hostapd hostile hot hotel hotkey hour hourly house household housing how
    however huge human humanity humble humor hundred hungry hunt hunter hurricane hurry hurt husband
    hybrid hypervisor hyphen hypothesis ice icon id idea ideal ideally identical identification
    identifier identify identity ideology idiot idle idrac ie if ignore ill illegal illness illusion
    illustrate illustration ilo image imagine immediate immediately immense immigrant immigration
    immune impact implement implementation implication implicit imply import importance important
    impose impossible impress impression impressive improve improvement impulse in incentive incident
    include included including income incorporate increase increasingly incredible indeed independence
    independent index indicate indication indicator indigenous indirect individual individually
    indoor induce industrial industry inevitable inevitably infant infect infection infer inference
    infinite inflation influence inform informal information infrastructure ingredient inhabit
    inherent inherit initial initially initiate initiative inject injection injure injury ink inner
    innocent innovation innovative input inquire inquiry insert inside insight insist inspect
    inspection inspector inspire install installation installed installer instance instant instantly
    instead instinct institute institution instruct instruction instructor instrument insufficient
    insurance intact integer integrate integrated integration integrity intellect intellectual
    intelligence intelligent intend intense intensity intensive intent intention interact interaction
    interactive intercept interest interested interesting interface interfere interior internal
    international internet interpret interpretation interrupt interval intervene intervention interview
    intimate into introduce introduction invade invasion invent invention inventory invest investigate
    investigation investigator investment investor invisible invitation invite invoke involve
    involvement ioctl ipsec ipv4 ipv6 iron irony irregular irrelevant island isolate isolated
    isolation issue item iterate iteration itself jacket jail jam january jar java javascript jdbc
    jealous jeans jet job join joint joke journal journalctl journalism journalist journey joy judge
    judgment juice july jump june jungle junior jurisdiction jury just justice justify keep keeper
    kernel kettle key keyboard keychain keymap keyring keyword kick kid kill killer kilometer kind
    king kingdom kiss kitchen knee knife knock knot know knowledge known lab label labor laboratory
    lack ladder lady lake lamp land landing landmark landlord landscape lane language lap laptop
    large largely laser last late lately later latest latin latter laugh launch launcher laundry law
    lawn lawsuit lawyer lay layer layout lazy lead leader leadership leading leaf league leak lean
    leap learn learner learning lease least leather leave lecture left leg legacy legal legend
    legislation legislative legislator legitimate lemon lend length lens lesson let letter level
    leverage liability liable liberal liberty library license lid lie life lifestyle lifetime lift
    light lighten lighting lightning like likely likewise limb limit limitation limited linear link
    linkage linked linker linux lion lip liquid list listen listener literally literary literature
    little live lively liver load loader loading loan lobby local locale localhost localize locate
    location lock locker locking log logger logging logic logical login logout logo lonely long
    lookup loop loose lose loss lost lot loud lounge love lovely lover low lower lowest loyal
    loyalty luck lucky luggage lumber lump lunch lung luxury machine machinery macro mad magazine
    magic magnetic magnitude mail mailbox mailer mailing main maintain maintenance major majority
    make maker makeup male mall mammal man manage managed management manager mandate mandatory
    manifest manipulate manipulation manner manual manually manufacture manufacturer manufacturing
    many map mapping marble march margin marine mark marker market marketing marriage married marry
    mask mass massive master match matching mate material mathematical mathematics matrix matter
    mature max maximum may maybe mayor me meal mean meaning meaningful meanwhile measure measurement
    meat mechanic mechanical mechanism medal media medical medication medicine medieval medium meet
    meeting melt member membership membrane memo memory mental mention menu merchant mercy mere
    merely merge merger merit mesh mess message messenger metadata metal meter method methodology
    metric metropolitan micro microphone microprocessor microscope microsoft microwave mid middle
    midnight might migrate migration mild military milk mill million mimic mind mine mineral minimal
    minimize minimum minister ministry minor minority minute miracle mirror misc miserable miss
    missile missing mission mistake mix mixed mixture mobile mode model moderate modern modest
    modification modify module molecule moment momentum monday money monitor monitoring monkey
    monster month monthly monument mood moon moral moreover morning mortgage mosaic most mostly
    mother motion motivate motivation motor mount mountain mouse mouth move movement movie much mud
    multiple multiply multi municipal murder muscle museum music musical musician must mutable mute
    mutex mutual my myself mysterious mystery myth nail naive naked name namely namespace naming
    narrow nasty nation national native natural naturally nature navigate navigation navy near nearby
    nearly neat necessary necessity neck need needle negative neglect negotiate negotiation neighbor
    neighborhood neither nerve nervous nest net netmask netstat network networking neural neutral
    never nevertheless new newly news newsletter newspaper next nice nickname night nightmare nine
    nineteen ninety ninth no nobody nod node noise noisy nominal nominate nomination none nonetheless
    nonprofit noon nor norm normal normally north northeast northern northwest nose not notable
    notebook note nothing notice notify notification notion november now nowhere nozzle nuclear null
    number numeric numerical numerous nurse nut nvme oak object objection objective obligation
    observation observe observer obsession obstacle obtain obvious obviously occasion occasional
    occasionally occupation occupy occur ocean october odd odds of off offense offensive offer
    offered offering office officer official offset often oil okay old olive olympic on once one
    ongoing onion online only onto open opener opening openly operate operating operation operational
    operator opinion opponent opportunity oppose opposite opposition opt optic optical optimal
    optimization optimize optimum option optional or oral orange orbit orchestra order ordinary
    ore organ organic organization organize orientation origin original originally other otherwise
    ought our ours ourselves out outcome outdoor outer outfit outline outlook output outrage outside
    outstanding oven over overall overcome overhead overlap overlay overlook overnight override
    overseas oversee overwhelm owe own owner ownership oxygen pace pack package packet pad page pain
    painful paint painter painting pair palace pale palm pan panel panic pants paper par parallel
    parameter parcel pardon parent parental park parking parliament part partial partially participant
    participate participation particular particularly partly partner partnership party pass passage
    passenger passing passion passive passport password past paste pat patch path patience patient
    patrol pattern pause pay payload payment payroll peace peaceful peak peanut peer pen penalty
    pencil pending penetrate penny pension people pepper per perceive percent percentage perception
    perfect perfectly perform performance performer perhaps period periodic permanent permanently
    permission permit persist persistence persistent person personal personality personally personnel
    perspective persuade persuasion pet phase phenomenon philosophy phone photo photograph photographer
    phrase physical physically physics piano pick picture pie piece pier pig pile pill pilot pin
    pine pink pioneer pipe pipeline pit pitch pizza place placement plain plan plane planet planner
    planning plant plasma plastic plate platform play player playground pleasant please pleasure
    plenty plot plug plugin plunge plural plus pocket poem poet poetry point pointer pointing poison
    pole police policy polish polite political politician politics poll pollute pollution pond pool
    poor pop popular popularity population porch pork port portable portal portion portrait portray
    pose position positive possess possession possibility possible possibly post postal poster
    potato potential potentially pound pour poverty powder power powerful powershell practical
    practically practice practitioner praise pray prayer preach precede precious precise precisely
    predict predictable prediction prefer preference prefix pregnant prejudice preliminary premise
    premium preparation prepare prescription presence present presentation preserve preset president
    presidential press pressure presumably presume pretend pretty prevail prevent prevention previous
    previously price pride priest primarily primary prime primitive prince princess principal
    principle print printer printing prior priority prison prisoner privacy private privilege prize
    pro probability probable probably probe problem procedure proceed process processor produce
    producer product production productive productivity profession professional professor profile
    profit profound program programmer programming progress progressive prohibit project projection
    prominent promise promote promotion prompt promptly proof proper properly property proportion
    proposal propose proposed prosecutor prospect protect protection protective protein protest
    protocol proud prove provide provider province provision proxy psychological psychology pub
    public publication publicity publicly publish publisher pull pulse pump punch punish punishment
    pupil purchase pure purely purple purpose purse pursue push put puzzle python qualifier qualify
    quality quantify quantity quantum quarter quarterback queen query quest question queue quick
    quickly quiet quietly quit quite quota quote rabbit race racial racism rack radar radial
    radiation radical radio radius rage raid rail railroad rain raise rally ram ramp ranch random
    randomly range rank rapid rapidly rare rarely rate rather rating ratio rational raw reach react
    reaction read readable reader readily reading ready real realistic reality realize really realm
    reason reasonable reasoning rebel reboot rebuild recall receipt receive receiver recent recently
    reception recipe recipient recognize recommend recommendation record recorder recording recover
    recovery recruit red reduce reduction refer reference referendum reflect reflection reform
    refresh refuse regard regarding regardless regime region regional register registration registry
    regret regular regularly regulate regulation regulatory reinforce reject rejection relate related
    relation relationship relative relatively relax release relevant reliability reliable relief
    relieve religion religious rely remain remaining remark remarkable remedy remember remind remote
    removal remove render renew rent repair repeat repeatedly replace replacement replay reply report
    reporter represent representation representative reproduce republic republican reputation request
    require requirement rescue research researcher resemble reservation reserve reservoir reset
    residence resident residential resign resist resistance resolution resolve resort resource
    respect respond response responsibility responsible rest restaurant restore restrain restrict
    restriction result resume retail retain retire retirement retreat retrieve return reveal revenue
    reverse review revise revision revival revive revolution revolutionary reward rhetoric rhythm
    rib ribbon rice rich rid ride rider ridge ridiculous rifle right rigid ring riot rise risk risky
    ritual river road roast robot robust rock rocket rod role roll rollback romantic roof room root
    rope rose rotate rotation rough roughly round route router routine routing row royal rub rubber
    ruin rule ruler run runner running rural rush rust safe safely safety sail sake salad salary
    sale sales salt same sample sampling sanction sand sandbox sandwich satellite satisfaction satisfy
    saturday sauce save saving savings saw say scale scan scanner scare scary scenario scene schedule
    scheme scholar scholarship school science scientific scientist scope score scramble scratch
    scream screen screenshot script scroll scrub sea seal search season seat second secondary secret
    secretary section sector secular secure security see seed seek seem segment seize seldom select
    selection selector self sell seller semantic semester senate senator send sender senior sense
    sensitive sensitivity sensor sentence separate separately separation september sequence sequential
    serial series serious seriously servant serve server serverless service session set setter
    setting settings settle settlement seven seventeen seventh seventy several severe severely sex
    sexual shade shadow shake shall shallow shame shape share shareholder sharp shatter she shed
    sheep sheer sheet shelf shell shelter shift shine ship shirt shock shoe shoot shop shopping
    shore short shortage shortly shot should shoulder shout shove show shower shrink shrug shut
    shutdown sibling sick side sidebar sigh sight sign signal signature significance significant
    significantly silence silent silk silly silver similar similarly simple simplicity simplify
    simply simulate simulation simultaneous sin since sing singer single sink sir sister sit site
    situation six sixteen sixth sixty size sketch ski skill skilled skin skip skirt skull sky slam
    slap slave sleep sleeve slice slide slight slightly slip slope slot slow slowly small smart smash
    smell smile smoke smooth snap snapshot sneak snow so soak soap soccer social society sock socket
    soda soft software soil solar soldier sole solely solid solution solve some somebody somehow
    someone something sometimes somewhat somewhere son song soon sophisticated sorry sort soul sound
    soup source south southeast southern southwest space span spare spark spawn speak speaker special
    specialist specialize specialty species specific specifically specification specify specimen
    spectacular spectrum speech speed spell spelling spend sphere spider spill spin spirit spiritual
    split spoke sponsor spoon sport spot spouse spray spread spring spy squad square squeeze stability
    stable stack stadium staff stage stair stake stamp stand standard standing star stare start
    startup state statement static station statistical statistics status statute stay steady steal
    steam steel steep steer stem step stereo stick stiff still stimulate stimulus stir stock stomach
    stone stop storage store storm story stove straight strain strand strange stranger strap strategy
    straw stream street strength strengthen stress stretch strict strictly strike string strip stroke
    strong strongly structure struggle stub student studio study stuff stumble stupid style subject
    submit subnet subscribe subscription subsequent subsequently subset substance substantial
    substantially subtle suburb succeed success successful successfully such suck sudden suddenly
    suffer sufficient sugar suggest suggestion suicide suit suitable suite sum summary summer summit
    sun sunday sunlight sunny super superb superior supermarket supermicro supervision supervisor
    supplement supply support supporter suppose supposed supreme sure surely surface surge surgeon
    surgery surplus surprise surprised surprising surround survey survival survive survivor suspect
    suspend suspend sustain swap swear sweep sweet swell swift swim swing switch symbol symbolic
    symlink sympathetic sympathy symptom sync synchronize syndrome syntax synthesis system systematic
    tab table tablet tackle tactic tag tail take tale talent talk tall tank tap tape target tariff
    task taste tax taxi tea teach teacher teaching team tear tech technical technique technological
    technology teen teenager telephone telescope television tell temp temperature template temple
    temporary ten tend tendency tender tennis tension tent term terminal terminate terms terrible
    territory terror terrorism test testify testimony testing text texture than thank thanks that
    theater theme themselves then theology theory therapy there thereby therefore thermal these they
    thick thief thigh thin thing think thinking third thirst thirteen thirty this thorough thoroughly
    those though thought thousand thread threat threaten three threshold throat through throughout
    throw thumb thunder thursday thus ticket tide tie tight tightly tile till tilt timber time
    timeline timeout timer timestamp tiny tip tire tired tissue title to tobacco today toe together
    toggle toilet token tolerance tolerate tomato tomorrow tone tongue tonight too tool toolbox
    toolkit tooth top topic topology torch toss total totally touch tough tour tourism tourist
    tournament toward towel tower town toxic toy trace track tracker traction trade trademark
    tradition traditional traffic tragedy trail train trainer training trait trajectory transaction
    transcript transfer transform transformation transition translate translation transmission transmit
    transparent transport trap trash travel tray treasure treat treatment treaty tree tremendous
    trend trial triangle tribe trick trigger trim trip triumph troop tropical trouble truck true
    truly trunk trust truth try tube tuesday tug tuition tunnel turbine turn turning tutorial tv
    twelve twenty twice twin twist two type typical typically ugly ultimate ultimately umbrella
    unable uncertain uncertainty uncle uncomfortable uncover under undergo undergraduate underground
    underlying undermine understand understanding undertake undo unemployed unemployment unexpected
    unfair unfortunately unhappy uniform union unique unit unite unity universal universe university
    unknown unless unlike unlikely unlock unmount unpack unplug unreal unreliable unresolved unsafe
    unstable unusual until unto up upcoming update upgrade upload upon upper upset urban urge urgent
    usage use used useful user username utility utilize vacation vacuum valid validate validation
    validity valley valuable value valve van vanish variable variance variation variety various vary
    vast vegetable vehicle vendor venture venue verb verbal verify version vertical very vessel
    veteran via viable victim victory video view viewer village violate violation violence violent
    virtual virtually virtue virus visible vision visit visitor visual vital vivid vlan vocabulary
    voice void volatile volume voluntary volunteer vote voter vulnerable wage wait wake walk wall
    wallet wander want war warehouse warm warmth warn warning warrant warranty warrior wash waste
    watch water wave way we weak weakness wealth wealthy weapon wear weather web webhook website
    wedding wednesday week weekend weekly weigh weight weird welcome welfare well west western wet
    whale what whatever wheat wheel when whenever where whereas wherever whether which while whip
    whisper white who whoever whole wholly whom whose why wide widely widespread width wife wild
    wildlife will willing willingness win wind window wine wing winner winter wire wireless wireguard
    wireshark wisdom wise wish with withdraw within without witness wolf woman wonder wonderful wood
    wooden word work worker workflow working workload workout workplace workshop world worldwide
    worried worry worse worsen worst worth worthy would wound wrap wrapper write writer writing
    wrong xor yard yeah year yearly yell yellow yes yesterday yet yield you young your yours yourself
    youth zero zip zone zoo zoom
    ansible airflow argocd autostart awk btrfs ceph choco chmod chown clipboard cloudflare cmdlet
    conpty coreutils cpu cron crontab csv curl debian dhcp dism diskpart dll dns dockerfile docx
    dotenv efi entra esxi exfat ext4 fastcgi fedora firewalld flatpak fluentbit fortios grafana
    graphql grep grpc grub haproxy helm htop http https icmp imap initrd ipconfig ipmi iptables iscsi
    jenkins journalctl json jwt kafka kbd kibana kubectl kubelet kvm ldap libreoffice loki lvm lxc
    mariadb mbr mikrotik mkdir mkfs mongodb mountpoint msi mssql mtu mysql nas nat netsh nfs nftables
    nginx nmap nodejs npm ntfs ntp nvim oauth ocsp oidc openbsd openssl openvpn opnsense ospf packer
    pam pfsense php pip pkcs png postgres postgresql pptx prometheus proxmox psutil pwsh pytest qemu
    qos radmin raid rdp rds redis regedit repo revproxy robocopy rpm rsync rustc rustup saas samba san
    sas scp sdn sed semver sftp sfx sha256 sha512 siem smb smtp snmp soc ssh ssl stdio stdout stderr
    sudo svg sysctl systemd tarball tcp tcpdump terraform tftp tmux toml tracert traefik tsv ttl
    ubuntu uefi ufw ups url uac vcenter vdi vhd vhdx vim vmware vnc vpc vrf vscode vxlan waf wget
    win32 winget winrm wsl xfs xlsx xml xor yaml zfs zsh
    """.split()
    return {w.lower() for w in raw if 2 <= len(w) <= 48 and w.isascii() and w.isalpha()}


def main() -> None:
    words: set[str] = set()
    words |= load_system_or_curated_words()
    shield_rs = ROOT / "crates" / "viet-engine" / "src" / "shield.rs"
    predict_rs = ROOT / "crates" / "viet-engine" / "src" / "predict.rs"
    words |= extract_quoted_words(shield_rs, ["IT_KEYWORDS", "ENGLISH_WORDS", "EN_MODE_ONLY_WORDS"])
    words |= extract_quoted_words(predict_rs, ["EN_TECH_DICT"])

    # Mandatory M1.4 overlap tokens
    words |= {
        "mail", "email", "gmail", "prompt", "fix", "for", "file", "code", "server",
        "ram", "port", "git", "push", "pull", "build", "test", "log", "logs", "docs",
        "nas", "sas", "bus", "tar", "var", "max", "ver", "xor", "box", "show", "flow",
        "ping", "vlan", "raid", "nvme", "deploy", "check", "error", "cargo", "unikey",
        "evkey", "vikey", "vietkey", "viettype", "zalo", "slack", "teams", "outlook",
    }

    sorted_words = sorted(words)
    offsets: list[int] = []
    data = bytearray()
    header_size = 16
    block_count = (len(sorted_words) + BLOCK_SIZE - 1) // BLOCK_SIZE
    index_size = block_count * 4
    data_start = header_size + index_size

    for bi in range(block_count):
        block = sorted_words[bi * BLOCK_SIZE : (bi + 1) * BLOCK_SIZE]
        offsets.append(data_start + len(data))
        data.append(len(block))
        prev = b""
        for word in block:
            wb = word.encode("ascii")
            plen = 0
            limit = min(len(prev), len(wb), 255)
            while plen < limit and prev[plen] == wb[plen]:
                plen += 1
            suffix = wb[plen:]
            data.append(plen)
            data.append(len(suffix))
            data.extend(suffix)
            prev = wb

    out = bytearray()
    out.extend(b"VKFD")
    out.extend(struct.pack("<III", 1, len(sorted_words), block_count))
    for off in offsets:
        out.extend(struct.pack("<I", off))
    out.extend(data)

    OUT_PATH.write_bytes(bytes(out))
    print(f"Wrote {OUT_PATH}: {len(sorted_words)} words, {block_count} blocks, {len(out)} bytes")


if __name__ == "__main__":
    main()
