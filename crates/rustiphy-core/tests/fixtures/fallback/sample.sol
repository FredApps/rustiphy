// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "./IERC20.sol";
import {Ownable} from "./access/Ownable.sol";

/// Vault. contract Fake {}
contract Vault is Ownable {
    uint256 public constant FEE = 3;

    struct Position {
        uint256 amount;
    }

    event Deposited(address who, uint256 amount);

    modifier onlyOpen() {
        _;
    }

    constructor(address owner) {
        init(owner);
    }

    function deposit(uint256 amount) external onlyOpen returns (uint256) {
        string memory s = "} function nope() {";
        return fee(amount);
    }

    function fee(uint256 amount) internal pure returns (uint256) {
        return amount * FEE;
    }

    function init(address owner) internal {}
}

interface IVault {
    function deposit(uint256 amount) external returns (uint256);
}
