# Símbolos: biblioteca visual e catálogo

A biblioteca visual (181 símbolos, em `testes/symbols`, fora deste repositório) é a referência do desenho. O catálogo (`argio-catalog`, 209 tipos) é a referência dos terminais e do comportamento. Os desenhos ficam em `crates/argio-desktop/src/symbol/` ([ADR-033](ADR.md#adr-033--desenho-dos-símbolos-e-terminais-dos-detectores)).

## Regras de alinhamento

- Coordenadas em unidades de grade, com `y` para baixo e origem no centro do símbolo.
- Terminais de cima em `y = −2` e de baixo em `y = 2`. Cada polo ocupa uma coluna, a 2 unidades da vizinha: um polo em `0`, dois em `±1`, três em `−2, 0, 2` e quatro em `−3, −1, 1, 3`. Os conjuntos de cinco condutores usam colunas a 1 unidade.
- O detector de três fios tem `BN` (+) em `(0, −2)`, `BU` (−) em `(0, 2)` e a saída `BK` em `(2, 0)`. O de quatro fios tem `BK` em `(2, −1)` e `WH` em `(2, 1)`.
- Todo terminal tem um traço que acaba nele, em qualquer estado. O teste `every_lead_should_end_on_a_terminal` confere os 209 tipos.
- As letras do desenho são nomes de terminais e siglas da norma, ficam de pé em qualquer rotação e não se traduzem.

## Correspondência

"—" indica um tipo do catálogo sem símbolo próprio na biblioteca visual: foi desenhado no mesmo estilo, a partir do símbolo mais próximo.

### Alimentação

| Tipo do catálogo | Símbolo da biblioteca visual |
| --- | --- |
| `source.dc2` | — |
| `source.dc.pair` | `PositiveNegativeSupply` |
| `source.battery` | `Battery` |
| `source.dc.plus` | `Positive` |
| `source.dc.minus` | `Negative` |
| `source.ac.l` | `PhaseL` |
| `source.ac.n` | `NeutralN` |
| `source.ac.pe` | `ProtectiveSupply` |
| `source.ac.earth` | `ProtectiveEarth` |
| `source.ac.ln` | `PhaseNeutralSupply` |
| `source.ac.lnpe` | `SinglePhaseSupply` |
| `source.ac.3l` | `ThreePhaseSupply` |
| `source.ac.3lpe` | `ThreePhaseEarthSupply` |
| `source.ac.3ln` | `ThreePhaseNeutralSupply` |
| `source.ac.3lnpe` | `ThreePhaseNeutralEarthSupply` |
| `supply.socket` | `PowerSocket` |
| `supply.transformer` | `Transformer` |
| `supply.transformer.iii` | `TransformerThreePhase` |

### Proteção e seccionamento

| Tipo do catálogo | Símbolo da biblioteca visual |
| --- | --- |
| `protection.fuse.i` | `Fuse` |
| `protection.fuse.ii` | `FuseBipolar` |
| `protection.fuse.iii` | `FuseTripolar` |
| `protection.fuse.iiin` | `FuseTetrapolar` |
| `protection.fuse.in` | — |
| `protection.fuse_disconnector.i` | `FusedDisconnectorSingle` |
| `protection.fuse_disconnector.in` | `FusedDisconnectorNeutral` |
| `protection.fuse_disconnector.ii` | `FusedDisconnector` |
| `protection.fuse_disconnector.iii` | `FusedDisconnectorTripolar` |
| `protection.fuse_disconnector.iiin` | `FusedDisconnectorTripolarNeutral` |
| `switch.disconnector.i` | `Disconnector` |
| `switch.disconnector.ii` | `DisconnectorBipolar` |
| `switch.disconnector.iii` | `DisconnectorTripolar` |
| `switch.disconnector.in` | — |
| `switch.disconnector.iiin` | — |
| `protection.mcb.i` | `CircuitBreaker1P` |
| `protection.mcb.in` | `CircuitBreaker1PN` |
| `protection.mcb.ii` | `CircuitBreaker2P` |
| `protection.mcb.iii` | `CircuitBreaker3P` |
| `protection.mcb.iiin` | `CircuitBreaker4P` |
| `protection.motor_breaker.i` | `MotorProtectionBreakerSingle` |
| `protection.motor_breaker.ii` | `MotorProtectionBreakerBipolar` |
| `protection.motor_breaker.iii` | `MotorProtectionBreaker` |
| `protection.motor_breaker.in` | — |
| `protection.motor_breaker.iiin` | — |
| `protection.rcd.in` | `DifferentialBreaker` |
| `protection.rcd.iiin` | `DifferentialBreakerTetrapolar` |
| `protection.overload` | `ThermalOverload` |
| `protection.spd.in` | — |
| `protection.spd.iiin` | — |

### Contatores e interruptores

| Tipo do catálogo | Símbolo da biblioteca visual |
| --- | --- |
| `switch.manual.i` | `Switch1P` |
| `contactor.i` | `Contactor` |
| `switch.manual.ii` | `Switch2P` |
| `contactor.ii` | `ContactorBipolar` |
| `switch.manual.iii` | `Switch3P` |
| `contactor.iii` | `ContactorTripolar` |
| `switch.manual.iiii` | `Switch4P` |
| `contactor.iiii` | `ContactorTetrapolar` |

### Contatos

| Tipo do catálogo | Símbolo da biblioteca visual |
| --- | --- |
| `contact.aux.no` | `ContactNO`, `AuxiliaryNO` |
| `contact.aux.nc` | `ContactNC`, `AuxiliaryNC` |
| `contact.aux.no_nc` | `ContactNONC` |
| `contact.aux.co` | `ContactChangeover` |
| `contact.timed_on.no` | `TimerContactNO` |
| `contact.timed_off.no` | `TimerOffContactNO` |
| `contact.timed_on_off.no` | — |
| `contact.timed_on.nc` | `TimerContactNC` |
| `contact.timed_off.nc` | `TimerOffContactNC` |
| `contact.timed_on_off.nc` | — |
| `contact.timed_on.no_nc` | `TimerContactNONC` |
| `contact.timed_off.no_nc` | `TimerOffContactNONC` |
| `contact.timed_on_off.no_nc` | — |
| `contact.timed_on.co` | `TimerContactChangeover` |
| `contact.timed_off.co` | `TimerOffContactChangeover` |
| `contact.timed_on_off.co` | — |

### Botões, comutadores e fins de curso

| Tipo do catálogo | Símbolo da biblioteca visual |
| --- | --- |
| `button.momentary.no` | `PushButtonNO` |
| `button.mushroom.no` | `MushroomButtonNO` |
| `switch.maintained.no` | `RotarySwitchNO` |
| `switch.limit.no` | `LimitSwitchRoller` |
| `button.momentary.nc` | `PushButtonNC` |
| `button.mushroom.nc` | `MushroomButtonNC` |
| `switch.maintained.nc` | `RotarySwitchNC` |
| `switch.limit.nc` | `RollerSwitchNC` |
| `button.momentary.no_nc` | `PushButtonNONC` |
| `button.mushroom.no_nc` | `MushroomButtonNONC` |
| `switch.maintained.no_nc` | `RotarySwitchNONC` |
| `switch.limit.no_nc` | `RollerSwitchNONC` |
| `button.momentary.co` | `PushButtonChangeover` |
| `button.mushroom.co` | `MushroomButtonChangeover` |
| `switch.maintained.co` | `RotarySwitchChangeover` |
| `switch.limit.co` | `RollerSwitchChangeover` |
| `button.emergency.nc` | `EmergencyStop` |
| `switch.selector.2` | `Selector2Positions` |
| `switch.selector.3` | `Selector3Positions` |
| `switch.limit.lever.no` | `LimitSwitchLever` |

### Detectores

| Tipo do catálogo | Símbolo da biblioteca visual |
| --- | --- |
| `detector.thermostat.no` | — |
| `detector.vacuum.no` | — |
| `detector.pressure.no` | — |
| `detector.thermostat.nc` | — |
| `detector.vacuum.nc` | — |
| `detector.pressure.nc` | — |
| `detector.magnetic.2w.no` | `MagneticTwoWireNO` |
| `detector.magnetic.2w.nc` | `MagneticTwoWireNC` |
| `detector.magnetic.npn.no` | `MagneticNpnNO` |
| `detector.magnetic.npn.nc` | `MagneticNpnNC` |
| `detector.magnetic.npn.no_nc` | — |
| `detector.magnetic.pnp.no` | `MagneticPnpNO` |
| `detector.magnetic.pnp.nc` | `MagneticPnpNC` |
| `detector.magnetic.pnp.no_nc` | — |
| `detector.capacitive.2w.no` | `CapacitiveTwoWireNO` |
| `detector.capacitive.2w.nc` | `CapacitiveTwoWireNC` |
| `detector.capacitive.npn.no` | `CapacitiveNpnNO` |
| `detector.capacitive.npn.nc` | `CapacitiveNpnNC` |
| `detector.capacitive.npn.no_nc` | — |
| `detector.capacitive.pnp.no` | `CapacitivePnpNO` |
| `detector.capacitive.pnp.nc` | `CapacitivePnpNC` |
| `detector.capacitive.pnp.no_nc` | — |
| `detector.inductive.2w.no` | `InductiveTwoWireNO` |
| `detector.inductive.2w.nc` | `InductiveTwoWireNC` |
| `detector.inductive.npn.no` | `InductiveNpnNO` |
| `detector.inductive.npn.nc` | `InductiveNpnNC` |
| `detector.inductive.npn.no_nc` | — |
| `detector.inductive.pnp.no` | `InductivePnpNO` |
| `detector.inductive.pnp.nc` | `InductivePnpNC` |
| `detector.inductive.pnp.no_nc` | — |
| `detector.photo.2w.no` | `PhotoReceiverTwoWireNO` |
| `detector.photo.2w.nc` | `PhotoReceiverTwoWireNC` |
| `detector.photo.npn.no` | `PhotoReceiverNpnNO` |
| `detector.photo.npn.nc` | `PhotoReceiverNpnNC` |
| `detector.photo.npn.no_nc` | — |
| `detector.photo.pnp.no` | `PhotoReceiverPnpNO` |
| `detector.photo.pnp.nc` | `PhotoReceiverPnpNC` |
| `detector.photo.pnp.no_nc` | — |
| `detector.photo.emitter` | `PhotoEmitter` |
| `detector.reflex.2w.no` | `PhotoelectricTwoWireNO` |
| `detector.reflex.2w.nc` | `PhotoelectricTwoWireNC` |
| `detector.reflex.npn.no` | `PhotoelectricNpnNO` |
| `detector.reflex.npn.nc` | `PhotoelectricNpnNC` |
| `detector.reflex.pnp.no` | `PhotoelectricPnpNO` |
| `detector.reflex.pnp.nc` | `PhotoelectricPnpNC` |
| `detector.proximity.2w.no` | `ProximityTwoWireNO` |
| `detector.proximity.2w.nc` | `ProximityTwoWireNC` |
| `detector.proximity.npn.no` | `ProximityNpnNO` |
| `detector.proximity.npn.nc` | `ProximityNpnNC` |
| `detector.proximity.pnp.no` | `ProximityPnpNO` |
| `detector.proximity.pnp.nc` | `ProximityPnpNC` |
| `detector.photo.barrier.no` | `PhotoelectricBarrier` |

### Bobinas e sinalização

| Tipo do catálogo | Símbolo da biblioteca visual |
| --- | --- |
| `coil.relay` | `ContactorCoil`, `RelayCoil`, `TimerCoil`, `TimerOffCoil`, `TimerOnOffCoil` |
| `coil.latching` | `DoubleCoil` |
| `signal.pulse_counter` | `PulseCoil` |
| `signal.siren` | `Siren` |
| `signal.buzzer` | `Buzzer` |
| `signal.bell` | `Bell` |
| `signal.horn` | `Horn` |
| `lamp.flashing` | `FlashingLamp` |
| `lamp.indicator` | `Indicator` |
| `coil.impulse` | `PulseCoil` |
| `relay.complete` | `Relay` |
| `lamp.pilot` | `PilotLamp` |

### Motores e potência

| Tipo do catálogo | Símbolo da biblioteca visual |
| --- | --- |
| `power.resistor.i` | `Resistor` |
| `power.resistor.iii` | `ResistorTriple` |
| `power.autotransformer.iii` | — |
| `motor.ac.1ph` | `MotorSinglePhase` |
| `motor.ac.3ph` | `MotorThreePhase` |
| `motor.ac.3ph.star_delta` | `MotorSixTerminal` |
| `motor.ac.3ph.as_1ph` | — |
| `motor.ac.dahlander` | `MotorDahlander` |
| `motor.ac.two_speed` | `MotorTwoSpeed` |
| `motor.ac.wound_rotor` | `MotorSlipRing` |
| `motor.stepper.bipolar` | — |
| `motor.stepper.unipolar` | — |
| `motor.dc.pm` | `MotorDC` |
| `motor.dc.separate` | `MotorDCSeparate` |
| `motor.brake` | — |

### Bornes, cabos e conectores

| Tipo do catálogo | Símbolo da biblioteca visual |
| --- | --- |
| `terminal_block.round.2` | `Terminal` |
| `terminal_block.round.3` | — |
| `terminal_block.round.4` | — |
| `terminal_block.square.small` | — |
| `terminal_block.square.medium` | — |
| `terminal_block.square.large` | — |
| `cable.multicore.2` | `CableTwoCore` |
| `cable.multicore.entry.2` | — |
| `connector.in.2` | `PlugFemale` |
| `connector.out.2` | `PlugMale` |
| `cable.multicore.3` | `CableThreeCore` |
| `cable.multicore.entry.3` | — |
| `connector.in.3` | — |
| `connector.out.3` | — |
| `cable.multicore.4` | — |
| `cable.multicore.entry.4` | — |
| `connector.in.4` | — |
| `connector.out.4` | — |
| `cable.multicore.5` | — |
| `cable.multicore.entry.5` | — |
| `connector.in.5` | — |
| `connector.out.5` | — |

### Conversores, diodo e eletroválvula

A entrada fica em cima, a saída embaixo e o comando à direita, a 3 unidades do centro (a 2 no variador CC monofásico), em `y = −1, 0, 1`. A partida eletrônica tem `A1` em `(3, −1)` e `A2` em `(3, 1)`.

| Tipo do catálogo | Símbolo da biblioteca visual |
| --- | --- |
| `power.diode` | `Diode` |
| `supply.rectifier` | `Rectifier` |
| `supply.psu.1ph` | `PowerSupply` |
| `supply.psu.3ph` | `PowerSupplyThreePhase` |
| `coil.solenoid` | `SolenoidCoil` |
| `power.soft_starter` | `SoftStarter` |
| `power.drive.ac.ii` | `DriveSinglePhase` |
| `power.drive.ac.iii` | `DriveThreePhase` |
| `power.drive.dc.ii` | — |
| `power.drive.dc.iii` | — |
| `power.rectifier.2x2` | `RectifierBlock` |
| `power.rectifier.2x3` | `RectifierBlockTwoThree` |
| `power.rectifier.3x2` | `RectifierBlockThreeTwo` |
| `power.rectifier.3x3` | `RectifierBlockThree` |
| `power.controller.ac` | `ControllerAc` |
| `power.controller.dc` | `ControllerDc` |

## Só na biblioteca visual

Os 17 símbolos abaixo não têm tipo no catálogo.

- **Variações de desenho de um tipo que já existe** (10) — `FuseStriker`, `FuseTripolarStriker`, `ThermalContactNO`, `ThermalContact`, `ThermalContactNONC`, `ThermalContactChangeover`, `TerminalTwo`, `TerminalThree`, `TerminalFour`, `Connector`.
- **Fios, que são desenhados pelo editor e não são componentes** (7) — `PhaseWire`, `NeutralWire`, `ProtectiveWire`, `ThreeWires`, `Junction`, `Crossing`, `Branch`.

No sentido contrário, 50 tipos do catálogo não têm símbolo próprio na biblioteca visual.
