@echo off
title Flashr
echo Flashr: connecting the ISO as a drive...
@FIND@
if defined ISO echo Flashr: the ISO is drive %ISO%
